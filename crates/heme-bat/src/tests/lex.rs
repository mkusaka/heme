//! `bbat_lex_tests.blood`, ported test by test.
//!
//! Every line's spans tile it, each kind lands on the byte that earns it, and the state carried
//! across lines equals the one the state-only pass builds.
use crate::detect::LANGS;
use crate::lex::*;
use crate::simd::find_byte_fast;

/// A line's spans cover every byte exactly once.
#[track_caller]
fn assert_spans_tile(line: impl AsRef<str>, spans: impl AsRef<[TokenSpan]>) {
    let (line, spans) = (line.as_ref(), spans.as_ref());
    if line.is_empty() {
        assert!(spans.is_empty());
        return;
    }
    assert!(!spans.is_empty());
    let mut prev = 0;
    for sp in spans {
        assert!(sp.end > prev);
        prev = sp.end;
    }
    assert_eq!(prev as usize, line.len());
}

fn span_kind_at(spans: impl AsRef<[TokenSpan]>, byte: usize) -> Option<TokenKind> {
    let span = spans.as_ref().iter().find(|s| s.end as usize > byte);
    span.map(|s| s.kind)
}

/// Every byte of `lo..hi` carries `kind`.
fn bx_kind_covers(spans: impl AsRef<[TokenSpan]>, lo: usize, hi: usize, kind: TokenKind) -> bool {
    (lo..hi).all(|i| span_kind_at(spans.as_ref(), i) == Some(kind))
}

#[track_caller]
fn assert_bx_kind_at(spans: impl AsRef<[TokenSpan]>, at: usize, kind: TokenKind) {
    assert_eq!(span_kind_at(spans, at), Some(kind));
}

/// A whole line is one span of `kind`.
#[track_caller]
fn assert_bx_whole(line: impl AsRef<str>, spans: impl AsRef<[TokenSpan]>, kind: TokenKind) {
    let spans = spans.as_ref();
    assert_eq!(spans.len(), 1);
    assert_bx_kind_at(spans, 0, kind);
    assert_spans_tile(line, spans);
}

/// Lex a line from a fresh state.
#[track_caller]
fn bx_one(lang: Lang, line: impl AsRef<str>) -> Vec<TokenSpan> {
    let line = line.as_ref();
    let mut spans = Vec::new();
    lex_line(lang, line.as_bytes(), &mut lex_state_normal(), &mut spans);
    assert_spans_tile(line, &spans);
    spans
}

/// Lex one more line on top of a carried state, and check the state-only pass against it.
#[track_caller]
fn bx_next(lang: Lang, line: impl AsRef<str>, state: LexState) -> (LexState, Vec<TokenSpan>) {
    let line = line.as_ref();
    let (mut next, mut mirror, mut spans) = (state, state, Vec::new());
    lex_line(lang, line.as_bytes(), &mut next, &mut spans);
    assert_spans_tile(line, &spans);
    scan_state_only(lang, line.as_bytes(), &mut mirror);
    assert_eq!(next, mirror);
    (next, spans)
}

/// Compare the two passes after each line, before a later line can reset them.
#[track_caller]
fn lex_multiline_check<S: AsRef<str>>(lang: Lang, lines: &[S]) -> LexState {
    let (mut st, mut mirror) = (lex_state_normal(), lex_state_normal());
    let mut spans = Vec::new();
    for line in lines {
        let line = line.as_ref();
        spans.clear();
        lex_line(lang, line.as_bytes(), &mut st, &mut spans);
        assert_spans_tile(line, &spans);
        scan_state_only(lang, line.as_bytes(), &mut mirror);
        assert_eq!(st, mirror);
    }
    st
}

// the tiling contract and the skip-pass contract

#[test]
fn a_byte_prefix_may_start_at_the_end_but_never_past_it() {
    assert!(slice_starts_with(b"abc", 1, "bc"));
    assert!(slice_starts_with(b"abc", 3, ""));
    assert!(!slice_starts_with(b"abc", 3, "c"));
    assert!(!slice_starts_with(b"abc", 4, ""));
    assert!(slice_eq_str(b"abc", 1, 3, "bc"));
    assert!(slice_eq_str(b"abc", 3, 3, ""));
    assert!(!slice_eq_str(b"abc", 1, 3, "bd"));
    assert!(!slice_eq_str(b"abc", 1, 3, "b"));
}

#[test]
fn token_and_mode_tags_stay_compact_on_the_highlighting_path() {
    assert!(size_of::<TokenKind>() == 1);
    assert!(size_of::<LexMode>() == 1);
    assert!(size_of::<TokenSpan>() == 8);
}

#[test]
fn tokenspan_lists_tile_a_line_and_name_the_span_covering_a_byte() {
    let spans: Vec<TokenSpan> = bx_one(Lang::Rust, "let x = 1;");
    assert_spans_tile("let x = 1;", &spans);
    assert!(spans.len() == 6);
    assert_bx_kind_at(&spans, 0, TokenKind::Keyword);
    assert_bx_kind_at(&spans, 8, TokenKind::Number);
    assert_bx_kind_at(&spans, 9, TokenKind::Punctuation);
    assert!(span_kind_at(&spans, 10).is_none());
    assert_bx_whole("plain", bx_one(Lang::Plaintext, "plain"), TokenKind::Plain);
    assert_bx_whole("// note", bx_one(Lang::Rust, "// note"), TokenKind::Comment);
}

#[test]
fn an_empty_line_has_no_spans_while_a_blank_line_is_plain_text() {
    let empty: Vec<TokenSpan> = bx_one(Lang::Plaintext, "");
    assert!(empty.is_empty());
    assert_spans_tile("", &empty);
    let blank: Vec<TokenSpan> = bx_one(Lang::Python, "   ");
    assert!(blank.len() == 1);
    assert!(bx_kind_covers(&blank, 0, 3, TokenKind::Plain));
}

#[test]
fn the_multi_line_checker_matches_scan_state_only_across_every_carried_construct() {
    assert!(
        lex_multiline_check(Lang::Rust, &["/* outer", "still */ let x = 1;"]) == lex_state_normal()
    );
    let open: LexState = lex_multiline_check(Lang::C, &["/* head", "body", "tail"]);
    assert!(open.mode == LexMode::BlockComment);
    assert!(open.depth == 0);
    assert!(lex_multiline_check(Lang::Blood, &["r#\"open", "tail\"#"]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Cpp, &["\"open\\", "tail\""]) == lex_state_normal());
    assert!(
        lex_multiline_check(Lang::JavaScript, &["`head \x24{", "x", "} tail`"]).mode
            == LexMode::Normal
    );
    assert!(
        lex_multiline_check(Lang::Css, &[".x { /*", "*/ color: blue;", "}"]).mode
            == LexMode::Normal
    );
    assert!(lex_multiline_check(Lang::Html, &["<a href=\"a", "b\">"]).mode == LexMode::Normal);
    assert!(lex_multiline_check(Lang::Json, &["{", "  \"a\": 1", "}"]) == lex_state_normal());
    assert!(
        lex_multiline_check(Lang::Yaml, &["text: |", "  one", "next: 1"]) == lex_state_normal()
    );
    assert!(lex_multiline_check(Lang::Toml, &["a = \"\"\"one", "two\"\"\""]) == lex_state_normal());
    assert!(
        lex_multiline_check(Lang::Markdown, &["```rust", "fn f() {}", "```"]) == lex_state_normal()
    );
}

#[test]
fn shell_comments_and_expansions_hide_only_quotes_within_their_own_boundaries() {
    assert!(lex_multiline_check(Lang::Shell, &["echo foo#bar \"x"]).mode == LexMode::ShellDouble);
    assert!(
        lex_multiline_check(Lang::Shell, &["echo foo#bar \"x", "tail\""]) == lex_state_normal()
    );
    assert!(lex_multiline_check(Lang::Shell, &["echo foo #bar \"x"]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Shell, &["x=\x24(echo \"hi"]).mode == LexMode::ShellDouble);
    assert!(
        lex_multiline_check(Lang::Shell, &["x=\x24(echo \"hi", "there\")"]) == lex_state_normal()
    );
    assert!(lex_multiline_check(Lang::Shell, &["x=`echo 'hi`"]) == lex_state_normal());
    assert!(
        lex_multiline_check(Lang::Shell, &["echo \"\x24(echo \"hi)"]).mode == LexMode::ShellDouble
    );
}

#[test]
fn compact_token_offsets_never_wrap_a_span_onto_earlier_bytes() {
    let mut spans: Vec<TokenSpan> = vec![];
    let limit = u32::MAX as usize;
    push_span(&mut spans, limit, TokenKind::Keyword);
    push_span(&mut spans, limit + 1, TokenKind::Plain);
    assert!(spans.len() == 1);
    assert!(spans[0].end == u32::MAX);
    spans.clear();
    push_span(&mut spans, limit + 2, TokenKind::Comment);
    assert!(spans.is_empty());
}

#[test]
fn an_embedded_yaml_hash_stays_in_the_plain_value_until_a_separated_comment() {
    let (state, spans) = bx_next(Lang::Yaml, "key: a#b | # rest", lex_state_normal());
    assert!(state == lex_state_normal());
    assert_bx_kind_at(&spans, 6, TokenKind::Plain);
    assert_bx_kind_at(&spans, 9, TokenKind::Plain);
    assert_bx_kind_at(&spans, 11, TokenKind::Comment);
    assert!(lex_multiline_check(Lang::Yaml, &["key: a#b |", "  body"]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Yaml, &["key: a #b |"]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Yaml, &["key: |#literal"]) == lex_state_normal());
}

#[test]
fn sql_identifier_quotes_hide_comment_openers_but_not_the_following_tokens() {
    let (state, spans) = bx_next(Lang::Sql, "SELECT `a/*` FROM t", lex_state_normal());
    assert!(state == lex_state_normal());
    assert!(bx_kind_covers(&spans, 7, 12, TokenKind::Tag));
    assert!(
        lex_multiline_check(Lang::Sql, &["SELECT `a``/*` FROM t /*", "body"]).mode
            == LexMode::BlockComment
    );
    assert!(lex_multiline_check(Lang::Sql, &["SELECT \"a\"\"/*\" FROM t"]) == lex_state_normal());
}

#[test]
fn a_web_block_comment_opener_at_end_of_line_owns_both_bytes() {
    for lang in [Lang::JavaScript, Lang::TypeScript, Lang::Css] {
        let (state, spans) = bx_next(lang, "x /*", lex_state_normal());
        assert!(state.mode == LexMode::BlockComment);
        assert_bx_kind_at(&spans, 1, TokenKind::Plain);
        assert!(bx_kind_covers(&spans, 2, 4, TokenKind::Comment));
        let (closed, tail) = bx_next(lang, "*/", state);
        assert!(closed.mode == LexMode::Normal);
        if lang != Lang::Css {
            assert!(closed.js_position == JsPosition::AfterValue);
        }
        assert_bx_whole("*/", &tail, TokenKind::Comment);
    }
}

#[test]
fn oversized_delimiter_lengths_saturate_and_full_hashes_still_close_matching_tags() {
    let tag = "a".repeat(256);
    let shell = lex_multiline_check(Lang::Shell, &[&format!("cat <<{}", tag), "body"]);
    assert!(shell.heredoc_len == u8::MAX);
    let (closed, _) = bx_next(Lang::Shell, &tag, shell);
    assert!(closed == lex_state_normal());
    let dollar = format!("\x24{}\x24", tag);
    let sql = lex_multiline_check(Lang::Sql, &[&dollar, "body"]);
    assert!(sql.mode == LexMode::SqlDollar);
    assert!(sql.delim == u8::MAX);
    let (done, _) = bx_next(Lang::Sql, dollar, sql);
    assert!(done == lex_state_normal());

    let indent = " ".repeat(65_536);
    assert!(lex_multiline_check(Lang::Yaml, &[format!("{}key: |", indent)]).depth == u16::MAX);
    let hashes = "#".repeat(65_536);
    assert!(lex_multiline_check(Lang::Rust, &[&format!("r{}\"", hashes), "\""]).depth == u16::MAX);
    let fence = lex_multiline_check(Lang::Markdown, &["~".repeat(65_536).as_str(), "~~~"]);
    assert!(
        fence.fence
            == Some(Fence {
                lang: Lang::Plaintext,
                delim: b'~',
                width: u16::MAX
            })
    );
}

#[test]
fn every_compiled_lexer_leaves_an_empty_line_empty_and_a_blank_line_plain() {
    for spec in &LANGS {
        let lang: Lang = spec.lang;
        let empty: Vec<TokenSpan> = bx_one(lang, "");
        assert!(empty.is_empty());
        let blank: Vec<TokenSpan> = bx_one(lang, "   ");
        assert!(blank.len() == 1);
        assert!(bx_kind_covers(&blank, 0, 3, TokenKind::Plain));
    }
}

// Rust

#[test]
fn rust_keywords_control_words_and_primitive_types_split_by_kind() {
    let line: Vec<TokenSpan> = bx_one(Lang::Rust, "pub fn main() -> u64 { 42 }");
    assert_bx_kind_at(&line, 0, TokenKind::Keyword);
    assert_bx_kind_at(&line, 4, TokenKind::Keyword);
    assert_bx_kind_at(&line, 7, TokenKind::Function);
    assert_bx_kind_at(&line, 17, TokenKind::TypeName);
    assert_bx_kind_at(&line, 23, TokenKind::Number);
    let flow: Vec<TokenSpan> = bx_one(Lang::Rust, "if x == 0 { return; }");
    assert_bx_kind_at(&flow, 0, TokenKind::Control);
    assert_bx_kind_at(&flow, 12, TokenKind::Control);
}

#[test]
fn rust_nested_block_comments_run_to_the_outermost_closer() {
    let spans: Vec<TokenSpan> = bx_one(Lang::Rust, "/* outer /* inner */ still */ code");
    assert!(spans.len() == 2);
    assert_bx_kind_at(&spans, 0, TokenKind::Comment);
    assert_bx_kind_at(&spans, 21, TokenKind::Comment);
    assert_bx_kind_at(&spans, 28, TokenKind::Comment);
    assert_bx_kind_at(&spans, 29, TokenKind::Plain);
    assert_bx_kind_at(&spans, 30, TokenKind::Plain);
}

#[test]
fn rust_raw_strings_keep_interior_quotes_and_continue_on_the_next_line() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Rust, "let s = r#\"hello ", lex_state_normal());
    assert!(st1.mode == LexMode::RustRaw);
    assert!(st1.depth == 1);
    assert_bx_kind_at(&sp1, 8, TokenKind::StringLit);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Rust, "\"world\"\"#;", st1);
    assert!(st2.mode == LexMode::Normal);
    assert_bx_kind_at(&sp2, 0, TokenKind::StringLit);
    assert_bx_kind_at(&sp2, 8, TokenKind::StringLit);
    assert_bx_kind_at(&sp2, 9, TokenKind::Punctuation);
}

#[test]
fn rust_lifetimes_are_variables_while_char_literals_are_strings() {
    let spans: Vec<TokenSpan> = bx_one(Lang::Rust, "fn f<'a>(x: &'a str) -> 'x' {");
    assert_bx_kind_at(&spans, 5, TokenKind::Variable);
    assert_bx_kind_at(&spans, 6, TokenKind::Variable);
    assert_bx_kind_at(&spans, 13, TokenKind::Variable);
    assert_bx_kind_at(&spans, 24, TokenKind::StringLit);
    assert_bx_kind_at(&spans, 25, TokenKind::StringLit);
    let esc: Vec<TokenSpan> = bx_one(Lang::Rust, "'\\n'");
    assert_bx_kind_at(&esc, 0, TokenKind::StringLit);
    assert_bx_kind_at(&esc, 1, TokenKind::Escape);
    assert_bx_kind_at(&esc, 2, TokenKind::Escape);
    assert_bx_kind_at(&esc, 3, TokenKind::StringLit);
}

#[test]
fn rust_raw_string_prefixes_must_start_a_token_even_on_skipped_lines() {
    assert!(lex_multiline_check(Lang::Rust, &["abcr\"x"]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Rust, &["'r\""]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Rust, &["123r\"x"]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Rust, &["#[cfg(/* open"]).mode == LexMode::BlockComment);
    assert!(lex_multiline_check(Lang::Rust, &["#[doc = r#\"open"]).mode == LexMode::RustRaw);
    assert!(lex_multiline_check(Lang::Rust, &["#[doc = \"/*\"]"]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::C, &["#include <x/*y>"]) == lex_state_normal());
}

#[test]
fn rust_attributes_and_macro_invocations_frame_their_payload() {
    let spans: Vec<TokenSpan> = bx_one(Lang::Rust, "#[derive(Debug)] println!(\"hi\");");
    assert_bx_kind_at(&spans, 0, TokenKind::Attribute);
    assert_bx_kind_at(&spans, 15, TokenKind::Attribute);
    assert_bx_kind_at(&spans, 17, TokenKind::Function);
    assert_bx_kind_at(&spans, 24, TokenKind::Operator);
    assert_bx_kind_at(&spans, 26, TokenKind::StringLit);
}

#[test]
fn rust_numeric_and_constant_literals_carry_their_own_kinds() {
    let spans: Vec<TokenSpan> = bx_one(Lang::Rust, "let a = 0xFF; let b = 1_000; let c = 3.14;");
    assert_bx_kind_at(&spans, 8, TokenKind::Number);
    assert_bx_kind_at(&spans, 22, TokenKind::Number);
    assert_bx_kind_at(&spans, 37, TokenKind::Number);
    let consts: Vec<TokenSpan> = bx_one(Lang::Rust, "let o = Some(true);");
    assert_bx_kind_at(&consts, 8, TokenKind::Constant);
    assert_bx_kind_at(&consts, 13, TokenKind::Constant);
}

#[test]
fn rust_block_comments_and_strings_carry_state_when_they_never_close() {
    let (cst, csp): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Rust, "/* never closed", lex_state_normal());
    assert!(cst.mode == LexMode::BlockComment);
    assert!(cst.depth == 1);
    assert_bx_kind_at(&csp, 0, TokenKind::Comment);
    let (sst, ssp): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Rust, "\"never closed", lex_state_normal());
    assert!(sst.mode == LexMode::Normal);
    assert_bx_kind_at(&ssp, 0, TokenKind::StringLit);
}

// Blood

#[test]
fn blood_attributes_namespaces_and_derived_structs_split_at_their_keywords() {
    let spans: Vec<TokenSpan> = bx_one(Lang::Blood, "@derive(Eq) namespace bbat");
    assert_bx_kind_at(&spans, 0, TokenKind::Attribute);
    assert_bx_kind_at(&spans, 7, TokenKind::Punctuation);
    assert_bx_kind_at(&spans, 8, TokenKind::TypeName);
    assert_bx_kind_at(&spans, 12, TokenKind::Keyword);
    let decl = bx_one(Lang::Blood, "@derive(Copy) struct Foo");
    assert_bx_kind_at(&decl, 0, TokenKind::Attribute);
    assert_bx_kind_at(&decl, 8, TokenKind::TypeName);
    assert_bx_kind_at(&decl, 14, TokenKind::Keyword);
    assert_bx_kind_at(&decl, 21, TokenKind::TypeName);
}

#[test]
fn blood_linear_provide_needs_and_fails_read_as_keywords() {
    let spans: Vec<TokenSpan> = bx_one(Lang::Blood, "linear fn take(fd: Fd) -> Fd { fd }");
    assert_bx_kind_at(&spans, 0, TokenKind::Keyword);
    assert_bx_kind_at(&spans, 10, TokenKind::Function);
    assert_bx_kind_at(&spans, 19, TokenKind::TypeName);
    assert_bx_kind_at(&spans, 26, TokenKind::TypeName);
    let clauses: Vec<TokenSpan> = bx_one(Lang::Blood, "fn load() needs { Fs } fails { Io } { () }");
    assert_bx_kind_at(&clauses, 10, TokenKind::Keyword);
    assert_bx_kind_at(&clauses, 18, TokenKind::TypeName);
    assert_bx_kind_at(&clauses, 23, TokenKind::Keyword);
}

#[test]
fn blood_byte_strings_escaped_chars_hex_and_underscore_numbers_keep_their_kinds() {
    let bytes: Vec<TokenSpan> = bx_one(Lang::Blood, "b\"bytes\\n\"");
    assert_bx_kind_at(&bytes, 0, TokenKind::StringLit);
    assert_bx_kind_at(&bytes, 7, TokenKind::Escape);
    assert_bx_kind_at(&bytes, 9, TokenKind::StringLit);
    let ch: Vec<TokenSpan> = bx_one(Lang::Blood, "'\\n'");
    assert_bx_kind_at(&ch, 0, TokenKind::StringLit);
    assert_bx_kind_at(&ch, 1, TokenKind::Escape);
    let nums: Vec<TokenSpan> = bx_one(Lang::Blood, "0xFF 16_777_216");
    assert_bx_kind_at(&nums, 0, TokenKind::Number);
    assert_bx_kind_at(&nums, 5, TokenKind::Number);
}

#[test]
fn blood_has_no_block_comments_while_line_and_doc_comments_run_on() {
    let spans = bx_one(Lang::Blood, "/* fn */ // note");
    assert!(bx_kind_covers(&spans, 0, 2, TokenKind::Operator));
    assert!(bx_kind_covers(&spans, 3, 5, TokenKind::Keyword));
    assert!(bx_kind_covers(&spans, 6, 8, TokenKind::Operator));
    assert!(bx_kind_covers(&spans, 9, 16, TokenKind::Comment));
    let (open_st, open_sp) = bx_next(Lang::Blood, "/* unclosed", lex_state_normal());
    assert!(open_st == lex_state_normal());
    assert!(bx_kind_covers(&open_sp, 0, 2, TokenKind::Operator));
    assert!(bx_kind_covers(&open_sp, 3, 11, TokenKind::Plain));
    assert_bx_whole(
        "// note",
        bx_one(Lang::Blood, "// note"),
        TokenKind::Comment,
    );
    assert_bx_whole(
        "/// doc",
        bx_one(Lang::Blood, "/// doc"),
        TokenKind::Comment,
    );
}

#[test]
fn blood_distinguishes_the_wildcard_from_named_and_escaped_identifiers() {
    let params = bx_one(Lang::Blood, "|_, _name, r#_|");
    assert_bx_kind_at(&params, 1, TokenKind::Keyword);
    assert!(bx_kind_covers(&params, 4, 9, TokenKind::Plain));
    assert!(bx_kind_covers(&params, 11, 14, TokenKind::Plain));
    assert_bx_whole("r#fn", bx_one(Lang::Blood, "r#fn"), TokenKind::Plain);
    assert!(bx_kind_covers(
        bx_one(Lang::Blood, "r#fn()"),
        0,
        4,
        TokenKind::Function
    ));
}

#[test]
fn blood_canonical_keywords_scalars_booleans_and_radix_literals_match_compiler() {
    for word in [
        "pub",
        "dyn",
        "from",
        "quote",
        "bundle",
        "default",
        "shareable",
    ] {
        let spans = bx_one(Lang::Blood, word);
        assert_bx_whole(word, &spans, TokenKind::Keyword);
    }
    for word in ["all", "fork", "race", "scope", "errdefer"] {
        let spans = bx_one(Lang::Blood, word);
        assert_bx_whole(word, &spans, TokenKind::Control);
    }
    for ty in [
        "simd", "buf", "bool", "str", "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "f16",
        "f32", "f64",
    ] {
        let spans = bx_one(Lang::Blood, ty);
        assert_bx_whole(ty, &spans, TokenKind::TypeName);
    }
    for phantom in ["u128", "i128", "f128"] {
        let spans = bx_one(Lang::Blood, phantom);
        assert_bx_whole(phantom, &spans, TokenKind::Plain);
    }
    for lit in ["true", "false"] {
        let spans = bx_one(Lang::Blood, lit);
        assert_bx_whole(lit, &spans, TokenKind::Constant);
    }
    for num in ["0b1010", "0o755", "0XFF", "0B11", "0O17"] {
        let spans = bx_one(Lang::Blood, num);
        assert_bx_whole(num, &spans, TokenKind::Number);
    }
}

#[test]
fn blood_rejects_hash_bracket_attributes_while_rust_and_c_keep_their_own_rules() {
    let outer = bx_one(Lang::Blood, "#[derive(Copy)]");
    assert_bx_kind_at(&outer, 0, TokenKind::Operator);
    assert_bx_kind_at(&outer, 1, TokenKind::Punctuation);
    assert!(bx_kind_covers(&outer, 2, 8, TokenKind::Function));
    let inner = bx_one(Lang::Blood, "#![allow(all)]");
    assert!(bx_kind_covers(&inner, 0, 2, TokenKind::Operator));
    assert_bx_kind_at(&inner, 2, TokenKind::Punctuation);
    let rs_attr = bx_one(Lang::Rust, "#[derive(Copy)]");
    assert_bx_whole("#[derive(Copy)]", &rs_attr, TokenKind::Attribute);
    let (rs_st, rs_sp) = bx_next(Lang::Rust, "/* outer", lex_state_normal());
    assert!(rs_st.mode == LexMode::BlockComment && rs_st.depth == 1);
    assert!(bx_kind_covers(&rs_sp, 0, 8, TokenKind::Comment));
    let (c_st, c_sp) = bx_next(Lang::C, "/* note", lex_state_normal());
    assert!(c_st.mode == LexMode::BlockComment);
    assert!(bx_kind_covers(&c_sp, 0, 7, TokenKind::Comment));
    for ty in ["u128", "i128", "f128"] {
        let spans = bx_one(Lang::Rust, ty);
        assert_bx_whole(ty, &spans, TokenKind::TypeName);
    }
}

// C and C++

#[test]
fn c_include_and_define_directives_expose_their_directives_and_paths() {
    let inc: Vec<TokenSpan> = bx_one(Lang::C, "#include <stdio.h>");
    assert_bx_kind_at(&inc, 0, TokenKind::Attribute);
    assert_bx_kind_at(&inc, 9, TokenKind::StringLit);
    assert_bx_kind_at(&inc, 17, TokenKind::StringLit);
    let def: Vec<TokenSpan> = bx_one(Lang::C, "#define MAX 42");
    assert_bx_kind_at(&def, 0, TokenKind::Attribute);
    assert_bx_kind_at(&def, 8, TokenKind::Constant);
    assert_bx_kind_at(&def, 12, TokenKind::Number);
}

#[test]
fn c_block_comments_continue_across_lines_while_escapes_and_numbers_split_by_kind() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::C, "int a = 1; /* open", lex_state_normal());
    assert_bx_kind_at(&sp1, 10, TokenKind::Plain);
    assert_bx_kind_at(&sp1, 11, TokenKind::Comment);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::C, "still inside", st1);
    assert!(bx_kind_covers(&sp2, 0, 12, TokenKind::Comment));
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::C, "close */ int b = 2;", st2);
    assert!(st3.mode == LexMode::Normal);
    assert_bx_kind_at(&sp3, 0, TokenKind::Comment);
    assert_bx_kind_at(&sp3, 9, TokenKind::TypeName);
    let call: Vec<TokenSpan> = bx_one(Lang::C, "printf(\"hi\\n\");");
    assert_bx_kind_at(&call, 0, TokenKind::Function);
    assert_bx_kind_at(&call, 7, TokenKind::StringLit);
    assert_bx_kind_at(&call, 10, TokenKind::Escape);
    let nums: Vec<TokenSpan> = bx_one(Lang::C, "int x = 0x1F + 3.14f;");
    assert_bx_kind_at(&nums, 8, TokenKind::Number);
    assert_bx_kind_at(&nums, 15, TokenKind::Number);
}

#[test]
fn a_c_string_that_ends_in_a_backslash_stays_open_for_the_next_line() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) = bx_next(Lang::C, "\"open\\", lex_state_normal());
    assert!(st1.mode == LexMode::CString);
    assert_bx_kind_at(&sp1, 0, TokenKind::StringLit);
    assert_bx_kind_at(&sp1, 5, TokenKind::Escape);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::C, "tail\"", st1);
    assert!(st2.mode == LexMode::Normal);
    assert_bx_kind_at(&sp2, 0, TokenKind::StringLit);
    assert_bx_kind_at(&sp2, 4, TokenKind::StringLit);
}

#[test]
fn cpp_templates_classes_and_std_types_keep_their_kinds() {
    let tpl: Vec<TokenSpan> = bx_one(Lang::Cpp, "template <typename T> class Vec2 {");
    assert_bx_kind_at(&tpl, 0, TokenKind::Keyword);
    assert_bx_kind_at(&tpl, 10, TokenKind::Keyword);
    assert_bx_kind_at(&tpl, 22, TokenKind::Keyword);
    assert_bx_kind_at(&tpl, 28, TokenKind::TypeName);
    let vec: Vec<TokenSpan> = bx_one(Lang::Cpp, "std::vector<int> v;");
    assert_bx_kind_at(&vec, 0, TokenKind::TypeName);
    assert_bx_kind_at(&vec, 5, TokenKind::TypeName);
    assert_bx_kind_at(&vec, 12, TokenKind::TypeName);
}

#[test]
fn a_cpp_raw_string_swallows_its_delimiter_quotes_and_parens() {
    // `R"x(a)"b)x"` holds a quote and a paren that only the `)` + delimiter + `"` tail ends.
    let raw: Vec<TokenSpan> = bx_one(Lang::Cpp, "auto s = R\"x(a)\"b)x\";");
    assert_bx_kind_at(&raw, 9, TokenKind::StringLit);
    assert_bx_kind_at(&raw, 10, TokenKind::StringLit);
    assert_bx_kind_at(&raw, 14, TokenKind::StringLit);
    assert_bx_kind_at(&raw, 16, TokenKind::StringLit);
    assert_bx_kind_at(&raw, 19, TokenKind::StringLit);
    assert_bx_kind_at(&raw, 20, TokenKind::Punctuation);
    let prefixed: Vec<TokenSpan> = bx_one(Lang::Cpp, "auto w = LR\"(tab\t)\" ;");
    assert_bx_kind_at(&prefixed, 9, TokenKind::StringLit);
    assert_bx_kind_at(&prefixed, 14, TokenKind::StringLit);
    assert_bx_kind_at(&prefixed, 18, TokenKind::StringLit);
    // C keeps no raw strings: the same bytes are an identifier and a string that closes early.
    let c_line: Vec<TokenSpan> = bx_one(Lang::C, "auto s = R\"x(a)\"b)x\";");
    assert_bx_kind_at(&c_line, 9, TokenKind::TypeName);
    assert_bx_kind_at(&c_line, 16, TokenKind::Plain);
    // C++ allows at most 16 delimiter bytes; 17 must not open a raw string.
    let max16: Vec<TokenSpan> = bx_one(
        Lang::Cpp,
        "auto a = R\"0123456789abcdef(q\"r)0123456789abcdef\";",
    );
    assert_bx_kind_at(&max16, 9, TokenKind::StringLit);
    assert_bx_kind_at(&max16, 30, TokenKind::StringLit);
    let over17: Vec<TokenSpan> = bx_one(
        Lang::Cpp,
        "auto b = R\"0123456789abcdefg(q\"r)0123456789abcdefg\";",
    );
    assert_bx_kind_at(&over17, 9, TokenKind::TypeName);
    assert_bx_kind_at(&over17, 31, TokenKind::Plain);
}

// Go and Zig

#[test]
fn go_raw_strings_continue_across_lines_inside_backticks() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Go, "s := `line one", lex_state_normal());
    assert!(st1.mode == LexMode::GoRaw);
    assert_bx_kind_at(&sp1, 0, TokenKind::Plain);
    assert_bx_kind_at(&sp1, 5, TokenKind::StringLit);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Go, "line two`", st1);
    assert!(st2.mode == LexMode::Normal);
    assert_bx_kind_at(&sp2, 0, TokenKind::StringLit);
    assert_bx_kind_at(&sp2, 8, TokenKind::StringLit);
}

#[test]
fn go_func_defer_chan_nil_and_block_comments_keep_their_kinds() {
    let fn_line: Vec<TokenSpan> = bx_one(Lang::Go, "func main() { defer f() }");
    assert_bx_kind_at(&fn_line, 0, TokenKind::Keyword);
    assert_bx_kind_at(&fn_line, 14, TokenKind::Control);
    assert_bx_kind_at(&fn_line, 20, TokenKind::Function);
    let vars: Vec<TokenSpan> = bx_one(Lang::Go, "var c chan int = nil");
    assert_bx_kind_at(&vars, 6, TokenKind::TypeName);
    assert_bx_kind_at(&vars, 11, TokenKind::TypeName);
    assert_bx_kind_at(&vars, 17, TokenKind::Constant);
    let comment: Vec<TokenSpan> = bx_one(Lang::Go, "/* note */ x := 1");
    assert_bx_kind_at(&comment, 0, TokenKind::Comment);
    assert_bx_kind_at(&comment, 10, TokenKind::Plain);
}

#[test]
fn zig_builtins_comptime_orelse_null_and_types_keep_their_kinds() {
    let imp: Vec<TokenSpan> = bx_one(Lang::Zig, "const std = @import(\"std\");");
    assert_bx_kind_at(&imp, 0, TokenKind::Keyword);
    assert_bx_kind_at(&imp, 12, TokenKind::Attribute);
    assert_bx_kind_at(&imp, 20, TokenKind::StringLit);
    let ct: Vec<TokenSpan> = bx_one(Lang::Zig, "const x = comptime fetch() orelse null;");
    assert_bx_kind_at(&ct, 10, TokenKind::Keyword);
    assert_bx_kind_at(&ct, 27, TokenKind::Operator);
    assert_bx_kind_at(&ct, 34, TokenKind::Constant);
    let add: Vec<TokenSpan> = bx_one(Lang::Zig, "fn add(a: u64, b: u64) u64");
    assert_bx_kind_at(&add, 3, TokenKind::Function);
    assert_bx_kind_at(&add, 10, TokenKind::TypeName);
    assert_bx_kind_at(&add, 18, TokenKind::TypeName);
}

#[test]
fn zig_multiline_string_lines_are_one_string_span() {
    let indented: Vec<TokenSpan> = bx_one(Lang::Zig, "    \\\\line one");
    assert_bx_kind_at(&indented, 0, TokenKind::Plain);
    assert_bx_kind_at(&indented, 4, TokenKind::StringLit);
    assert_bx_whole(
        "\\\\raw",
        bx_one(Lang::Zig, "\\\\raw"),
        TokenKind::StringLit,
    );
}

// Java

#[test]
fn java_annotations_public_class_int_literals_and_comments_keep_their_kinds() {
    let cls: Vec<TokenSpan> = bx_one(Lang::Java, "@Override public class Main {");
    assert_bx_kind_at(&cls, 0, TokenKind::Attribute);
    assert_bx_kind_at(&cls, 10, TokenKind::Keyword);
    assert_bx_kind_at(&cls, 17, TokenKind::Keyword);
    assert_bx_kind_at(&cls, 23, TokenKind::TypeName);
    let body: Vec<TokenSpan> = bx_one(Lang::Java, "/* note */ int x = 42;");
    assert_bx_kind_at(&body, 0, TokenKind::Comment);
    assert_bx_kind_at(&body, 11, TokenKind::TypeName);
    assert_bx_kind_at(&body, 19, TokenKind::Number);
}

#[test]
fn java_text_blocks_close_only_after_an_even_run_of_backslashes() {
    assert!(lex_multiline_check(Lang::Java, &["\"\"\"", "\\\"\"\""]).mode == LexMode::JavaText);
    assert!(lex_multiline_check(Lang::Java, &["\"\"\"", "\\\\\"\"\""]) == lex_state_normal());
}

#[test]
fn java_text_blocks_continue_across_lines() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Java, "String s = \"\"\"", lex_state_normal());
    assert!(st1.mode == LexMode::JavaText);
    assert_bx_kind_at(&sp1, 11, TokenKind::StringLit);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Java, "  text block", st1);
    assert!(bx_kind_covers(&sp2, 0, 12, TokenKind::StringLit));
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Java, "\"\"\"", st2);
    assert!(st3.mode == LexMode::Normal);
    assert_bx_kind_at(&sp3, 0, TokenKind::StringLit);
}

// TypeScript and JavaScript

fn assert_js_balanced(state: LexState) {
    assert!(state.mode == LexMode::Normal);
    assert!(state.js_blocks == 0 && state.js_conditions == 0);
}

#[test]
fn repeated_unclosed_js_and_ts_regex_probes_stop_at_the_1024_byte_cap() {
    let unclosed: String = "/[".repeat(20_000);
    let mut budget: usize = WEB_REGEX_PROBE_CAP;
    assert!(webjs_regex_end_budgeted(unclosed.as_bytes(), 0, &mut budget).is_none());
    assert!(budget == 0);
    assert!(webjs_regex_end_budgeted(unclosed.as_bytes(), 2, &mut budget).is_none());
    assert!(budget == 0);

    let fit_body: String = "a".repeat(WEB_REGEX_PROBE_CAP - 1);
    let over_body: String = "a".repeat(WEB_REGEX_PROBE_CAP);
    let at_cap: String = format!("/{}/g", fit_body);
    let over_cap: String = format!("/{}/g", over_body);
    let trail_esc: String = format!("/{}\\", fit_body);
    let mut esc_budget: usize = WEB_REGEX_PROBE_CAP;
    assert!(webjs_regex_end_budgeted(trail_esc.as_bytes(), 0, &mut esc_budget).is_none());
    assert!(esc_budget == 0);

    let mut ok_budget: usize = WEB_REGEX_PROBE_CAP;
    assert!(webjs_regex_end_budgeted(at_cap.as_bytes(), 0, &mut ok_budget) == Some(at_cap.len()));
    assert!(ok_budget == WEB_REGEX_PROBE_CAP);

    let many_ok: String = "/[a]/;".repeat(250);
    let prefix: String = "/[".repeat(600);
    let split_line: String = format!("{} `tpl`; /ok/", prefix);
    for lang in [Lang::JavaScript, Lang::TypeScript] {
        let (st, spans) = bx_next(lang, &unclosed, lex_state_normal());
        assert!(st.mode == LexMode::Normal);
        assert_bx_kind_at(&spans, 0, TokenKind::Operator);
        assert_bx_kind_at(&spans, 1, TokenKind::Punctuation);
        assert_bx_kind_at(&spans, unclosed.len() - 2, TokenKind::Operator);
        assert_bx_kind_at(&spans, unclosed.len() - 1, TokenKind::Punctuation);

        let (_, fit_spans) = bx_next(lang, &at_cap, lex_state_normal());
        assert!(bx_kind_covers(
            &fit_spans,
            0,
            at_cap.len(),
            TokenKind::StringLit
        ));
        let (_, over_spans) = bx_next(lang, &over_cap, lex_state_normal());
        assert_bx_kind_at(&over_spans, 0, TokenKind::Operator);

        let (_, ok_spans) = bx_next(lang, &many_ok, lex_state_normal());
        assert!(bx_kind_covers(&ok_spans, 0, 5, TokenKind::StringLit));
        assert!(bx_kind_covers(
            &ok_spans,
            many_ok.len() - 6,
            many_ok.len() - 1,
            TokenKind::StringLit
        ));

        let (_, short_spans) = bx_next(lang, "/[unclosed; /ok/", lex_state_normal());
        assert!(bx_kind_covers(&short_spans, 12, 16, TokenKind::StringLit));

        // Switching through a template literal on the same line does not reset the shared budget.
        let (_, split_spans) = bx_next(lang, &split_line, lex_state_normal());
        assert_bx_kind_at(&split_spans, split_line.len() - 4, TokenKind::Operator);
    }
}

#[test]
fn js_and_ts_regex_bodies_cannot_open_comments_or_hide_a_real_comment() {
    for lang in [Lang::JavaScript, Lang::TypeScript] {
        let (done, spans) = bx_next(lang, "const r = /[/*]/gi; x", lex_state_normal());
        assert_js_balanced(done);
        assert!(done.js_position == JsPosition::AfterValue);
        assert!(bx_kind_covers(&spans, 10, 18, TokenKind::StringLit));
        assert_bx_kind_at(&spans, 18, TokenKind::Punctuation);
        let (opened, more) = bx_next(lang, "return /[//]/; /* real", done);
        assert!(bx_kind_covers(&more, 7, 13, TokenKind::StringLit));
        assert_bx_kind_at(&more, 15, TokenKind::Comment);
        assert!(opened.mode == LexMode::BlockComment);
        assert_js_balanced(lex_multiline_check(
            lang,
            &["/a\\/[/*]/.test(s)", "x = /* note */ /[/*]/"],
        ));
        assert!(
            lex_multiline_check(lang, &["x / y /* real", "body"]).mode == LexMode::BlockComment
        );
        assert_js_balanced(lex_multiline_check(lang, &["`x\x24{/[/*]/.test(s)}`"]));
        for word in [
            "typeof", "void", "delete", "in", "of", "case", "throw", "yield", "await", "new",
        ] {
            let (state, _) = bx_next(lang, format!("{} /[/*]/", word), done);
            assert!(state.mode == LexMode::Normal && state.js_position == JsPosition::AfterValue);
        }
        let div = bx_one(lang, "obj.return / a / b");
        assert_bx_kind_at(&div, 11, TokenKind::Operator);
        assert_bx_kind_at(&div, 15, TokenKind::Operator);
    }
}

#[test]
fn jsx_closing_tags_and_fragments_cannot_start_regular_expressions() {
    for lang in [Lang::JavaScript, Lang::TypeScript] {
        let (state, tags) = bx_next(lang, "<li>one</li><li>two</li>", lex_state_normal());
        assert!(state.mode == LexMode::Normal);
        let names: Vec<usize> = vec![1, 9, 13, 21];
        for i in names {
            assert_bx_kind_at(&tags, i, TokenKind::Tag)
        }
        let (span, tight) = bx_next(lang, "<span>{done}/{total}</span>", lex_state_normal());
        assert_js_balanced(span);
        assert_bx_kind_at(&tight, 12, TokenKind::Operator);
        assert_bx_kind_at(&tight, 22, TokenKind::Tag);
        for token in tight {
            assert!(token.kind != TokenKind::StringLit);
        }
        let (td, spaced) = bx_next(lang, "<td>{a} / {b}</td>", lex_state_normal());
        assert_js_balanced(td);
        assert_bx_kind_at(&spaced, 8, TokenKind::Operator);
        assert_bx_kind_at(&spaced, 15, TokenKind::Tag);
        for token in spaced {
            assert!(token.kind != TokenKind::StringLit);
        }
        let (cell, grouped) = bx_next(lang, "<td>({a})/{b}</td>", lex_state_normal());
        assert_js_balanced(cell);
        assert_bx_kind_at(&grouped, 9, TokenKind::Operator);
        assert_bx_kind_at(&grouped, 15, TokenKind::Tag);
        for token in grouped {
            assert!(token.kind != TokenKind::StringLit);
        }
        assert_js_balanced(lex_multiline_check(
            lang,
            &["<div>Total <b/> {a}", "/{b}", "</div>"],
        ));
        let (_, link) = bx_next(lang, "<a href=\"/a\">Home</a></li>", lex_state_normal());
        assert_bx_kind_at(&link, 19, TokenKind::Tag);
        assert_bx_kind_at(&link, 23, TokenKind::Tag);
        let (_, fragments) = bx_next(lang, "cond ? <>a</> : <>b</>", lex_state_normal());
        assert_bx_kind_at(&fragments, 11, TokenKind::Punctuation);
        assert_bx_kind_at(&fragments, 20, TokenKind::Punctuation);
        assert!(
            lex_multiline_check(lang, &["return <>hi</> /* open comment"]).mode
                == LexMode::BlockComment
        );
        let (icon, icon_spans) =
            bx_next(lang, "<div><Icon/>{used}/{total}</div>", lex_state_normal());
        assert_js_balanced(icon);
        assert_bx_kind_at(&icon_spans, 6, TokenKind::Tag);
        assert_bx_kind_at(&icon_spans, 18, TokenKind::Operator);
        assert_bx_kind_at(&icon_spans, 28, TokenKind::Tag);
        for token in icon_spans {
            assert!(token.kind != TokenKind::StringLit);
        }
        let (p_st, p_spans) = bx_next(lang, "<p>(optional)</p>", lex_state_normal());
        assert_js_balanced(p_st);
        assert_bx_kind_at(&p_spans, 1, TokenKind::Tag);
        assert_bx_kind_at(&p_spans, 15, TokenKind::Tag);
        let sib_st = lex_state_normal();
        let (sib_st, _) = bx_next(lang, "<Layout>", sib_st);
        let (sib_st, s1) = bx_next(lang, "  <Sidebar />", sib_st);
        assert_bx_kind_at(&s1, 3, TokenKind::Tag);
        let (sib_st, s2) = bx_next(lang, "  <Content />", sib_st);
        assert_bx_kind_at(&s2, 3, TokenKind::Tag);
        let (sib_st, _) = bx_next(lang, "  {children}", sib_st);
        let (sib_st, s4) = bx_next(lang, "  <Aside />", sib_st);
        assert_bx_kind_at(&s4, 3, TokenKind::Tag);
        let (sib_st, s5) = bx_next(lang, "</Layout>", sib_st);
        assert_bx_kind_at(&s5, 2, TokenKind::Tag);
        assert_js_balanced(sib_st);
    }
}

#[test]
fn a_jsx_expression_island_keeps_a_template_literals_braces_and_interpolations() {
    for lang in [Lang::JavaScript, Lang::TypeScript] {
        let (state, spans) = bx_next(lang, "<div x={`a}b`}>{y}</div>", lex_state_normal());
        assert_js_balanced(state);
        // The brace inside the template is text; the island still closes at the brace after it.
        assert_bx_kind_at(&spans, 9, TokenKind::StringLit);
        assert_bx_kind_at(&spans, 10, TokenKind::StringLit);
        assert_bx_kind_at(&spans, 11, TokenKind::StringLit);
        assert_bx_kind_at(&spans, 13, TokenKind::Punctuation);
        assert_bx_kind_at(&spans, 20, TokenKind::Tag);
        let (nested, inner) = bx_next(lang, "<div x={`a${b}c`} />", lex_state_normal());
        assert_js_balanced(nested);
        assert_bx_kind_at(&inner, 9, TokenKind::StringLit);
        assert_bx_kind_at(&inner, 10, TokenKind::Punctuation);
        assert_bx_kind_at(&inner, 12, TokenKind::Property);
        assert_bx_kind_at(&inner, 14, TokenKind::StringLit);
        assert_bx_kind_at(&inner, 15, TokenKind::StringLit);
        assert_bx_kind_at(&inner, 16, TokenKind::Punctuation);
    }
}

#[test]
fn a_jsx_template_island_50_000_levels_deep_lexes_from_the_heap_not_the_os_stack() {
    // Each `${` opens an expression island in the template, and the backtick inside it opens the
    // next template while suspending the depth it was written at, so one `${` unit is one heap
    // frame: 50,000 of them plus the attribute's own island. Recursion overflowed the OS stack on a
    // row like this; the flat loop keeps those frames on the heap and still tiles.
    let units: String = "\x24{`".repeat(50_000);
    let open: String = format!("<div x={{`{}", units);
    for lang in [Lang::JavaScript, Lang::TypeScript] {
        let (open_state, spans) = bx_next(lang, &open, lex_state_normal());
        // No template closes, so the row ends inside the tag and the last byte is template text.
        assert!(open_state.mode == LexMode::JsxTag);
        assert_bx_kind_at(&spans, open.len() - 1, TokenKind::StringLit);
        // Balanced, every island closes on its own pair and the row ends as the tag's own `>`.
        // The last enclosing backtick is literal text, not the punctuation of a tag the island
        // closed too early: only `/>` earns the row's final span.
        let pairs: String = "`}".repeat(50_001);
        let closed: String = format!("<div x={{`{}{} />", units, pairs);
        let (closed_state, closed_spans) = bx_next(lang, &closed, lex_state_normal());
        assert_js_balanced(closed_state);
        assert_bx_kind_at(&closed_spans, closed.len() - 5, TokenKind::StringLit);
        assert_bx_kind_at(&closed_spans, closed.len() - 1, TokenKind::Punctuation);
    }
}

#[test]
fn a_jsx_expression_island_restores_its_depth_across_interpolations_and_regexes() {
    for lang in [Lang::JavaScript, Lang::TypeScript] {
        // Both interpolations close back into the template, so the `->` stays literal text and the
        // tag still ends at `/>` rather than at the `>` written in the template.
        let piped: &str = "<div title={`\x24{a} \x24{b} -> c`} />";
        let (piped_state, piped_spans) = bx_next(lang, piped, lex_state_normal());
        assert_js_balanced(piped_state);
        assert_bx_kind_at(&piped_spans, 13, TokenKind::Punctuation);
        assert_bx_kind_at(&piped_spans, 16, TokenKind::Punctuation);
        assert_bx_kind_at(&piped_spans, 21, TokenKind::Punctuation);
        assert_bx_kind_at(&piped_spans, 24, TokenKind::StringLit);
        assert_bx_kind_at(&piped_spans, 27, TokenKind::StringLit);
        assert_bx_kind_at(&piped_spans, 28, TokenKind::Punctuation);
        assert_bx_kind_at(&piped_spans, piped.len() - 1, TokenKind::Punctuation);
        // A `>` after an interpolated template is a comparison in the island, not a tag close.
        let compared: &str = "<div x={fn(`a\x24{b}`, c > d)} />";
        let (cmp_state, cmp_spans) = bx_next(lang, compared, lex_state_normal());
        assert_js_balanced(cmp_state);
        assert_bx_kind_at(&cmp_spans, 11, TokenKind::StringLit);
        assert_bx_kind_at(&cmp_spans, 17, TokenKind::StringLit);
        assert_bx_kind_at(&cmp_spans, 22, TokenKind::Punctuation);
        assert_bx_kind_at(&cmp_spans, 26, TokenKind::Punctuation);
        assert_bx_kind_at(&cmp_spans, compared.len() - 1, TokenKind::Punctuation);
        // `style={{` opens depth two: the first template gives that depth back, so the second
        // template's braces are text as well and only the `}}` after it closes the object, then
        // the island.
        let styled: &str = "<div style={{ width: `\x24{w}px`, top: `\x24{t}px` }} />";
        let (style_state, style_spans) = bx_next(lang, styled, lex_state_normal());
        assert_js_balanced(style_state);
        assert_bx_kind_at(&style_spans, 22, TokenKind::Punctuation);
        assert_bx_kind_at(&style_spans, 28, TokenKind::StringLit);
        assert_bx_kind_at(&style_spans, 36, TokenKind::StringLit);
        assert_bx_kind_at(&style_spans, 43, TokenKind::StringLit);
        assert_bx_kind_at(&style_spans, 45, TokenKind::Punctuation);
        assert_bx_kind_at(&style_spans, 46, TokenKind::Punctuation);
        assert_bx_kind_at(&style_spans, styled.len() - 1, TokenKind::Punctuation);
        // A regex literal inside an island containing `//` must not open a line comment and trap
        // the tag open: `id="k"` stays an attribute and the tag closes cleanly.
        let regexed: &str = "<a href={u.replace(/^https?:\\/\\//, \"\")} id=\"k\">x</a>;";
        let (rx_state, rx_spans) = bx_next(lang, regexed, lex_state_normal());
        assert_js_balanced(rx_state);
        assert_bx_kind_at(&rx_spans, 40, TokenKind::Property);
        assert_bx_kind_at(&rx_spans, regexed.len() - 1, TokenKind::Punctuation);
    }
}

/// A suspected tag must leave normal code and multiline comment openers visible.
fn assert_js_code_continues(lang: Lang, line: &str) {
    let (state, _) = bx_next(lang, line, lex_state_normal());
    assert_js_balanced(state);
    let (next, spans) = bx_next(lang, "const y = 1", state);
    assert_js_balanced(next);
    assert!(bx_kind_covers(&spans, 0, 5, TokenKind::Keyword));
    for start in [state, next] {
        let (open, comment) = bx_next(lang, "/* multi-line comment", start);
        assert!(open.mode == LexMode::BlockComment);
        assert_bx_whole("/* multi-line comment", &comment, TokenKind::Comment);
        let (closed, _) = bx_next(lang, "*/", open);
        assert_js_balanced(closed);
    }
}

#[test]
fn typescript_type_parameters_and_assertions_do_not_hide_subsequent_code() {
    for line in [
        "const id = <T>(x: T): T => x",
        "const List = <T,>(props: Props<T>) => <div>{props.n}</div>",
        "const fn = <T extends Foo>(x: T) => x",
        "type Mapper = <A, B>(a: A) => B",
    ] {
        assert_js_code_continues(Lang::TypeScript, line);
        let spans = bx_one(Lang::TypeScript, line);
        let angle = find_byte(line.as_bytes(), 0, line.len(), b'<');
        assert_bx_kind_at(&spans, angle, TokenKind::Operator);
    }
    assert_js_code_continues(Lang::TypeScript, "const el = <HTMLElement>node");
    let (state, code) = bx_next(
        Lang::TypeScript,
        "const x = <HTMLElement>el; const y = 1; /* multi-line",
        lex_state_normal(),
    );
    assert_bx_kind_at(&code, 27, TokenKind::Keyword);
    assert!(state.mode == LexMode::BlockComment);
}

#[test]
fn comparison_operators_after_values_and_calls_cannot_open_jsx_tags() {
    for lang in [Lang::JavaScript, Lang::TypeScript] {
        assert_js_code_continues(lang, "if (a <b && c > d) { init() }");
        assert_js_code_continues(lang, "const z = f(x)<y");
        assert_bx_kind_at(
            bx_one(lang, "if (a <b && c > d) { init() }"),
            6,
            TokenKind::Operator,
        );
        assert_bx_kind_at(bx_one(lang, "const z = f(x)<y"), 14, TokenKind::Operator);
    }
}

#[test]
fn js_slash_context_survives_identifiers_non_null_assertions_newlines_and_comments() {
    for lang in [Lang::JavaScript, Lang::TypeScript] {
        for word in [
            "from",
            "type",
            "module",
            "async",
            "declare",
            "readonly",
            "override",
            "abstract",
            "namespace",
            "get",
            "set",
            "as",
            "is",
            "keyof",
            "infer",
            "satisfies",
        ] {
            let (state, _) = bx_next(
                lang,
                format!("const x = {} / 2 /* open comment", word),
                lex_state_normal(),
            );
            assert!(state.mode == LexMode::BlockComment);
        }
        let (_, div) = bx_next(lang, "const y = from / to / 2", lex_state_normal());
        assert_bx_kind_at(&div, 15, TokenKind::Operator);
        assert_bx_kind_at(&div, 20, TokenKind::Operator);
        assert!(
            lex_multiline_check(lang, &["const x = total", "  / count /* open comment"]).mode
                == LexMode::BlockComment
        );
        assert!(
            lex_multiline_check(
                lang,
                &["const x = total /* note", "*/ / count /* open comment"]
            )
            .mode
                == LexMode::BlockComment
        );
        assert!(
            lex_multiline_check(lang, &["foo() / 2 /* open comment"]).mode == LexMode::BlockComment
        );
        assert!(
            lex_multiline_check(lang, &["const x = {} / 2 /* open comment"]).mode
                == LexMode::BlockComment
        );
    }
    assert!(
        lex_multiline_check(Lang::TypeScript, &["map.get(k)! / 2 /* open comment"]).mode
            == LexMode::BlockComment
    );
    assert!(lex_multiline_check(Lang::TypeScript, &["!/[/*]/.test(s)"]).mode == LexMode::Normal);
}

#[test]
fn a_js_condition_or_statement_block_can_be_followed_by_a_regex_statement() {
    for lang in [Lang::JavaScript, Lang::TypeScript] {
        for prefix in [
            "if (cond)",
            "if (a) { init() }",
            "while (ok())",
            "for (;;)",
            "with (obj)",
        ] {
            let (state, spans) = bx_next(
                lang,
                format!("{} /[/*]/.test(s)", prefix),
                lex_state_normal(),
            );
            assert_js_balanced(state);
            assert!(bx_kind_covers(
                &spans,
                prefix.len() + 1,
                prefix.len() + 7,
                TokenKind::StringLit
            ));
        }
        let (done, glued) = bx_next(lang, "if (a) { init() }/[/*]/.test(s)", lex_state_normal());
        assert_js_balanced(done);
        assert!(bx_kind_covers(&glued, 17, 23, TokenKind::StringLit));
        assert_js_balanced(lex_multiline_check(
            lang,
            &["if (ok(", "x)) {", "init()", "}", "/[/*]/.test(s)"],
        ));
    }
}

#[test]
fn typescript_interface_type_and_async_declarations_keep_their_kinds() {
    let iface: Vec<TokenSpan> = bx_one(Lang::TypeScript, "interface Row { readonly id: number }");
    assert_bx_kind_at(&iface, 0, TokenKind::Keyword);
    assert_bx_kind_at(&iface, 10, TokenKind::TypeName);
    assert_bx_kind_at(&iface, 16, TokenKind::Keyword);
    assert_bx_kind_at(&iface, 25, TokenKind::Plain);
    assert_bx_kind_at(&iface, 29, TokenKind::TypeName);
    let alias: Vec<TokenSpan> = bx_one(Lang::TypeScript, "type Id = string;");
    assert_bx_kind_at(&alias, 0, TokenKind::Keyword);
    assert_bx_kind_at(&alias, 5, TokenKind::TypeName);
    assert_bx_kind_at(&alias, 10, TokenKind::TypeName);
    let fn_line: Vec<TokenSpan> =
        bx_one(Lang::TypeScript, "async function load(): Promise<void> {}");
    assert_bx_kind_at(&fn_line, 0, TokenKind::Keyword);
    assert_bx_kind_at(&fn_line, 6, TokenKind::Keyword);
    assert_bx_kind_at(&fn_line, 15, TokenKind::Function);
    assert_bx_kind_at(&fn_line, 23, TokenKind::TypeName);
}

#[test]
fn js_template_brace_nesting_uses_a_sticky_overflow_sentinel_and_preserves_outer_depth() {
    let b253: String = "{".repeat(253);
    let c254: String = "}".repeat(254);
    let ok_line: String = format!("`\x24{{{}`in`{}`", b253, c254);
    let (ok_st, _) = bx_next(Lang::JavaScript, ok_line, lex_state_normal());
    assert_js_balanced(ok_st);
    assert!(ok_st.depth == 0 && ok_st.template_nesting == 0);

    let closes300: String = "}".repeat(300);
    for extra in [254, 259] {
        let opens: String = "{".repeat(extra);
        let (sat, _) = bx_next(
            Lang::JavaScript,
            format!("`\x24{{{}`in`", opens),
            lex_state_normal(),
        );
        assert!(sat.mode == LexMode::Interpolation && sat.depth == u16::MAX);
        let (still, _) = bx_next(Lang::JavaScript, &closes300, sat);
        assert!(still.mode == LexMode::Interpolation && still.depth == u16::MAX);
    }

    let near_max = LexState {
        mode: LexMode::Interpolation,
        depth: u16::MAX - 1,
        ..lex_state_normal()
    };
    let (at_max, _) = bx_next(Lang::JavaScript, "{", near_max);
    assert!(at_max.depth == u16::MAX);
    let (sticky, _) = bx_next(Lang::JavaScript, "}}", at_max);
    assert!(sticky.mode == LexMode::Interpolation && sticky.depth == u16::MAX);

    let (d5, _) = bx_next(
        Lang::JavaScript,
        "`a\x24{`b\x24{`c\x24{`d\x24{{k:`e\x24{{m:`f\x24{1}`",
        lex_state_normal(),
    );
    assert!(d5.mode == LexMode::Interpolation && d5.depth == 2);
    let (d5_one, _) = bx_next(Lang::JavaScript, "}", d5);
    assert!(d5_one.mode == LexMode::Interpolation && d5_one.depth == 1);
    let (d5_outer, _) = bx_next(Lang::JavaScript, "}`", d5_one);
    assert!(d5_outer.mode == LexMode::Interpolation && d5_outer.depth == 2);
    let (d5_done, d5_spans) = bx_next(Lang::JavaScript, "}}`}`}`}`; const y = 2", d5_outer);
    assert_js_balanced(d5_done);
    assert!(d5_done.depth == 0 && d5_done.template_nesting == 0);
    assert_bx_kind_at(&d5_spans, 11, TokenKind::Keyword);

    let synth = LexState {
        mode: LexMode::Template,
        template_nesting: WEB_NEST_MAX + 1,
        depth: 0,
        ..lex_state_normal()
    };
    let (popped, _) = bx_next(Lang::JavaScript, "`}", synth);
    assert!(popped.mode == LexMode::Interpolation);
    assert!(popped.template_nesting == WEB_NEST_MAX);
    assert!(popped.depth == u16::MAX);
}

#[test]
fn deep_templates_unwind_overflow_before_restoring_an_outer_objects_brace_depth() {
    let (inner, _) = bx_next(
        Lang::JavaScript,
        "`a\x24{`b\x24{`c\x24{`d\x24{{key:`e\x24{`f\x24{1}`",
        lex_state_normal(),
    );
    assert!(inner.mode == LexMode::Interpolation);
    assert!(inner.depth == 1);
    let (outer, _) = bx_next(Lang::JavaScript, "}`", inner);
    assert!(outer.mode == LexMode::Interpolation);
    assert!(outer.depth == 2);
    let (done, spans) = bx_next(Lang::JavaScript, "}}`}`}`}`; const x = 1", outer);
    assert!(done.mode == LexMode::Normal && done.js_position == JsPosition::AfterValue);
    assert!(done.depth == 0 && done.template_nesting == 0);
    assert_bx_kind_at(&spans, 11, TokenKind::Keyword);
}

#[test]
fn a_typescript_template_literal_nests_interpolations_across_lines() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::TypeScript, "const msg = `hello ", lex_state_normal());
    assert!(st1.mode == LexMode::Template);
    assert_bx_kind_at(&sp1, 0, TokenKind::Keyword);
    assert_bx_kind_at(&sp1, 12, TokenKind::StringLit);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::TypeScript, "\x24{name}, hi", st1);
    assert_bx_kind_at(&sp2, 0, TokenKind::Punctuation);
    assert_bx_kind_at(&sp2, 2, TokenKind::Plain);
    assert_bx_kind_at(&sp2, 6, TokenKind::Punctuation);
    assert_bx_kind_at(&sp2, 7, TokenKind::StringLit);
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(
        Lang::TypeScript,
        "to \x24{x + `nested \x24{y}`} world`;",
        st2,
    );
    assert!(st3.mode == LexMode::Normal);
    assert_bx_kind_at(&sp3, 3, TokenKind::Punctuation);
    assert_bx_kind_at(&sp3, 7, TokenKind::Operator);
    assert_bx_kind_at(&sp3, 9, TokenKind::StringLit);
    assert_bx_kind_at(&sp3, 17, TokenKind::Punctuation);
    assert_bx_kind_at(&sp3, 20, TokenKind::Punctuation);
    assert_bx_kind_at(&sp3, 21, TokenKind::StringLit);
    assert_bx_kind_at(&sp3, 22, TokenKind::Punctuation);
    assert_bx_kind_at(&sp3, 30, TokenKind::Punctuation);
}

#[test]
fn a_jsx_open_tag_continues_onto_the_next_line() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::TypeScript, "<Button", lex_state_normal());
    assert!(st1.mode == LexMode::JsxTag);
    assert_bx_kind_at(&sp1, 0, TokenKind::Punctuation);
    assert_bx_kind_at(&sp1, 1, TokenKind::Tag);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::TypeScript, "  onClick={fn}>", st1);
    assert!(st2.mode == LexMode::Normal);
    assert_bx_kind_at(&sp2, 2, TokenKind::Property);
    assert_bx_kind_at(&sp2, 9, TokenKind::Operator);
    assert_bx_kind_at(&sp2, 11, TokenKind::Property);
    assert_bx_kind_at(&sp2, 14, TokenKind::Punctuation);
}

#[test]
fn javascript_arrow_functions_and_block_comments_keep_their_kinds() {
    let arrow: Vec<TokenSpan> = bx_one(Lang::JavaScript, "const add = (a, b) => a + b;");
    assert_bx_kind_at(&arrow, 0, TokenKind::Keyword);
    assert_bx_kind_at(&arrow, 6, TokenKind::Plain);
    assert_bx_kind_at(&arrow, 19, TokenKind::Operator);
    assert_bx_kind_at(&arrow, 27, TokenKind::Punctuation);
    let (st, sp): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::JavaScript, "/* js", lex_state_normal());
    assert!(st.mode == LexMode::BlockComment);
    assert_bx_kind_at(&sp, 0, TokenKind::Comment);
}

// HTML and XML

#[test]
fn html_tags_attributes_and_entities_keep_their_kinds() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) = bx_next(Lang::Html, "<div", lex_state_normal());
    assert!(st1.mode == LexMode::MarkupTag);
    assert_bx_kind_at(&sp1, 0, TokenKind::Punctuation);
    assert_bx_kind_at(&sp1, 1, TokenKind::Tag);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Html, "  class=\"foo\">", st1);
    assert!(st2.mode == LexMode::Normal);
    assert_bx_kind_at(&sp2, 2, TokenKind::Property);
    assert_bx_kind_at(&sp2, 7, TokenKind::Operator);
    assert_bx_kind_at(&sp2, 8, TokenKind::StringLit);
    assert_bx_kind_at(&sp2, 13, TokenKind::Punctuation);
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Html, "a &amp; b", st2);
    assert!(st3.mode == LexMode::Normal);
    assert_bx_kind_at(&sp3, 0, TokenKind::Plain);
    assert_bx_kind_at(&sp3, 2, TokenKind::Escape);
    assert_bx_kind_at(&sp3, 6, TokenKind::Escape);
    assert_bx_kind_at(&sp3, 7, TokenKind::Plain);
}

#[test]
fn an_html_doctype_and_a_multi_line_comment_tile_their_lines() {
    let doc: Vec<TokenSpan> = bx_one(Lang::Html, "<!DOCTYPE html>");
    assert!(doc.len() == 1);
    assert_bx_kind_at(&doc, 0, TokenKind::Attribute);
    assert_bx_kind_at(&doc, 10, TokenKind::Attribute);
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Html, "<!-- open", lex_state_normal());
    assert!(st1.mode == LexMode::MarkupComment);
    assert_bx_kind_at(&sp1, 0, TokenKind::Comment);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Html, "still", st1);
    assert!(bx_kind_covers(&sp2, 0, 5, TokenKind::Comment));
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Html, "closed --> <p>hi</p>", st2);
    assert!(st3.mode == LexMode::Normal);
    assert_bx_kind_at(&sp3, 0, TokenKind::Comment);
    assert_bx_kind_at(&sp3, 9, TokenKind::Comment);
    assert_bx_kind_at(&sp3, 12, TokenKind::Tag);
}

#[test]
fn xml_declarations_and_cdata_sections_keep_their_kinds() {
    let decl: Vec<TokenSpan> = bx_one(Lang::Xml, "<?xml version=\"1.0\"?>");
    assert_bx_kind_at(&decl, 0, TokenKind::Attribute);
    assert_bx_kind_at(&decl, 14, TokenKind::StringLit);
    assert_bx_kind_at(&decl, 20, TokenKind::Attribute);
    let cdata: Vec<TokenSpan> = bx_one(Lang::Xml, "<![CDATA[ raw ]]>");
    assert_bx_kind_at(&cdata, 0, TokenKind::Punctuation);
    assert_bx_kind_at(&cdata, 9, TokenKind::Plain);
    assert_bx_kind_at(&cdata, 14, TokenKind::Punctuation);
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Xml, "<![CDATA[", lex_state_normal());
    assert!(st1.mode == LexMode::Cdata);
    assert_bx_kind_at(&sp1, 0, TokenKind::Punctuation);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Xml, "  raw text", st1);
    assert!(bx_kind_covers(&sp2, 0, 10, TokenKind::Plain));
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Xml, "]]>", st2);
    assert!(st3.mode == LexMode::Normal);
    assert_bx_kind_at(&sp3, 0, TokenKind::Punctuation);
    let xml_gt: Vec<TokenSpan> = bx_one(Lang::Xml, "<![CDATA[a > b]]>");
    assert!(bx_kind_covers(&xml_gt, 0, 9, TokenKind::Punctuation));
    assert!(bx_kind_covers(&xml_gt, 9, 14, TokenKind::Plain));
    assert!(bx_kind_covers(&xml_gt, 14, 17, TokenKind::Punctuation));
}

#[test]
fn html_cdata_opens_a_bogus_comment_closed_by_the_first_angle_bracket() {
    assert_bx_whole(
        "<![CDATA[ raw ]]>",
        bx_one(Lang::Html, "<![CDATA[ raw ]]>"),
        TokenKind::Comment,
    );
    assert_bx_whole(
        "<![CDATA[>",
        bx_one(Lang::Html, "<![CDATA[>"),
        TokenKind::Comment,
    );
    let early: Vec<TokenSpan> = bx_one(Lang::Html, "<![CDATA[ a > <p>hi</p>");
    assert!(bx_kind_covers(&early, 0, 13, TokenKind::Comment));
    assert_bx_kind_at(&early, 13, TokenKind::Plain);
    assert_bx_kind_at(&early, 14, TokenKind::Punctuation);
    assert_bx_kind_at(&early, 15, TokenKind::Tag);
    let quoted: Vec<TokenSpan> = bx_one(Lang::Html, "<![CDATA[\"a>b\" <p>");
    assert!(bx_kind_covers(&quoted, 0, 12, TokenKind::Comment));
    assert_bx_kind_at(&quoted, 12, TokenKind::Plain);
    assert_bx_kind_at(&quoted, 16, TokenKind::Tag);
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Html, "<![CDATA[ open", lex_state_normal());
    assert!(st1.mode == LexMode::BogusComment);
    assert_bx_whole("<![CDATA[ open", &sp1, TokenKind::Comment);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Html, "still", st1);
    assert!(st2.mode == LexMode::BogusComment);
    assert_bx_whole("still", &sp2, TokenKind::Comment);
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Html, "end > <p>hi</p>", st2);
    assert!(st3.mode == LexMode::Normal);
    assert!(bx_kind_covers(&sp3, 0, 5, TokenKind::Comment));
    assert_bx_kind_at(&sp3, 5, TokenKind::Plain);
    assert_bx_kind_at(&sp3, 7, TokenKind::Tag);
}

// CSS

#[test]
fn css_selectors_properties_colors_at_rules_and_important_keep_their_kinds() {
    let rule: Vec<TokenSpan> = bx_one(Lang::Css, ".class { color: #ff00aa; }");
    assert_bx_kind_at(&rule, 0, TokenKind::Function);
    assert_bx_kind_at(&rule, 9, TokenKind::Property);
    assert_bx_kind_at(&rule, 14, TokenKind::Punctuation);
    assert_bx_kind_at(&rule, 16, TokenKind::Constant);
    assert_bx_kind_at(&rule, 23, TokenKind::Punctuation);
    assert_bx_kind_at(&rule, 25, TokenKind::Punctuation);
    let media: Vec<TokenSpan> = bx_one(Lang::Css, "@media (max-width: 600px) {");
    assert_bx_kind_at(&media, 0, TokenKind::Attribute);
    assert_bx_kind_at(&media, 7, TokenKind::Punctuation);
    assert_bx_kind_at(&media, 8, TokenKind::Property);
    assert_bx_kind_at(&media, 17, TokenKind::Attribute);
    assert_bx_kind_at(&media, 19, TokenKind::Number);
    let vars: Vec<TokenSpan> = bx_one(Lang::Css, "--custom-var: 12px !important;");
    assert_bx_kind_at(&vars, 0, TokenKind::Variable);
    assert_bx_kind_at(&vars, 12, TokenKind::Attribute);
    assert_bx_kind_at(&vars, 14, TokenKind::Number);
    assert_bx_kind_at(&vars, 19, TokenKind::Keyword);
    assert_bx_kind_at(&vars, 29, TokenKind::Punctuation);
}

#[test]
fn a_css_block_comment_closes_and_resumes_selector_lexing() {
    let st: LexState = lex_multiline_check(Lang::Css, &["/* theme", "colors */ .x { }"]);
    assert!(st.mode == LexMode::Normal);
    let (s1, p1): (LexState, Vec<TokenSpan>) = bx_next(Lang::Css, "/* theme", lex_state_normal());
    assert!(s1.mode == LexMode::BlockComment);
    assert_bx_kind_at(&p1, 0, TokenKind::Comment);
}

#[test]
fn css_hash_identifiers_with_hyphens_stay_tag_tokens_inside_declaration_blocks() {
    let (st, nested): (LexState, Vec<TokenSpan>) = bx_next(
        Lang::Css,
        ".a { #abc-def { color: #abc; } }",
        lex_state_normal(),
    );
    assert!(st.mode == LexMode::Normal);
    assert!(bx_kind_covers(&nested, 5, 13, TokenKind::Tag));
    assert!(bx_kind_covers(&nested, 23, 27, TokenKind::Constant));
    assert_bx_kind_at(&nested, 27, TokenKind::Punctuation);
    let media: Vec<TokenSpan> = bx_one(
        Lang::Css,
        "@media all { #123456-bar { border-color: #abcd; } }",
    );
    assert!(bx_kind_covers(&media, 13, 24, TokenKind::Tag));
    assert!(bx_kind_covers(&media, 41, 46, TokenKind::Constant));
    let trail: Vec<TokenSpan> = bx_one(Lang::Css, "{ #fff- }");
    assert!(bx_kind_covers(&trail, 2, 7, TokenKind::Tag));
}

// Python

#[test]
fn python_triple_strings_continue_across_lines_for_both_quote_styles() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Python, "\"\"\"doc", lex_state_normal());
    assert!(st1.mode == LexMode::TripleString);
    assert!(st1.delim == b'"');
    assert_bx_kind_at(&sp1, 0, TokenKind::StringLit);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Python, "body text", st1);
    assert!(bx_kind_covers(&sp2, 0, 9, TokenKind::StringLit));
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Python, "\"\"\"", st2);
    assert!(st3.mode == LexMode::Normal);
    assert_bx_kind_at(&sp3, 0, TokenKind::StringLit);
    assert_bx_whole(
        "'''x'''",
        bx_one(Lang::Python, "'''x'''"),
        TokenKind::StringLit,
    );
}

#[test]
fn a_backslash_protects_the_quote_in_raw_python_strings_in_both_passes() {
    assert!(lex_multiline_check(Lang::Python, &["r\"a\\\"\"\"\""]) == lex_state_normal());
    let (state, spans) = bx_next(Lang::Python, "r\"a\\\"\" # end", lex_state_normal());
    assert!(state == lex_state_normal());
    assert_bx_kind_at(&spans, 7, TokenKind::Comment);
    assert!(lex_multiline_check(Lang::Python, &["r\"\"\"a\\\"\"\""]).mode == LexMode::TripleString);
}

#[test]
fn a_python_string_continues_across_a_trailing_backslash() {
    let (s1, p1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Python, "msg = \"one \\", lex_state_normal());
    assert!(s1.mode == LexMode::PyString);
    assert!(s1.delim == b'"');
    assert_bx_kind_at(&p1, 6, TokenKind::StringLit);
    assert_bx_kind_at(&p1, 11, TokenKind::Escape);
    let (s2, p2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Python, "two\" + x", s1);
    assert!(s2 == lex_state_normal());
    assert!(bx_kind_covers(&p2, 0, 4, TokenKind::StringLit));
    assert_bx_kind_at(&p2, 5, TokenKind::Operator);
    // A raw literal still continues on its trailing backslash.
    let (r1, rp): (LexState, Vec<TokenSpan>) = bx_next(Lang::Python, "r\"a\\", lex_state_normal());
    assert!(r1.mode == LexMode::PyString);
    assert!(r1.extra == 1u32);
    assert_bx_kind_at(&rp, 2, TokenKind::StringLit);
    assert_bx_kind_at(&rp, 3, TokenKind::StringLit);
    // An even run of backslashes escapes itself, so the literal ends at the line's end.
    assert!(lex_multiline_check(Lang::Python, &["x = \"open \\\\"]) == lex_state_normal());
    // An unescaped empty line also ends a continued single-line Python string.
    let (blank, _) = bx_next(Lang::Python, "", s1);
    assert!(blank == lex_state_normal());
    assert!(
        lex_multiline_check(Lang::Python, &["msg = \"one \\", "", "x = 1"]) == lex_state_normal()
    );
}

#[test]
fn python_raw_and_f_prefixes_and_decorators_keep_their_contents() {
    let raw: Vec<TokenSpan> = bx_one(Lang::Python, "r\"C:\\path\"");
    assert_bx_kind_at(&raw, 0, TokenKind::StringLit);
    assert_bx_kind_at(&raw, 4, TokenKind::StringLit);
    let fmt: Vec<TokenSpan> = bx_one(Lang::Python, "f\"{name}!\"");
    assert_bx_kind_at(&fmt, 0, TokenKind::StringLit);
    assert_bx_kind_at(&fmt, 3, TokenKind::StringLit);
    let deco: Vec<TokenSpan> = bx_one(Lang::Python, "@app.route(\"/\")");
    assert_bx_kind_at(&deco, 0, TokenKind::Attribute);
    assert_bx_kind_at(&deco, 10, TokenKind::Punctuation);
    assert_bx_kind_at(&deco, 11, TokenKind::StringLit);
    assert_bx_whole("# note", bx_one(Lang::Python, "# note"), TokenKind::Comment);
}

#[test]
fn python_keywords_definitions_and_constants_keep_their_kinds() {
    let line: Vec<TokenSpan> = bx_one(Lang::Python, "async def fetch(x): return None");
    assert_bx_kind_at(&line, 0, TokenKind::Keyword);
    assert_bx_kind_at(&line, 6, TokenKind::Keyword);
    assert_bx_kind_at(&line, 10, TokenKind::Function);
    assert_bx_kind_at(&line, 20, TokenKind::Control);
    assert_bx_kind_at(&line, 27, TokenKind::Constant);
    let cls: Vec<TokenSpan> = bx_one(Lang::Python, "class Row: pass");
    assert_bx_kind_at(&cls, 0, TokenKind::Keyword);
    assert_bx_kind_at(&cls, 6, TokenKind::TypeName);
    assert_bx_kind_at(&cls, 11, TokenKind::Keyword);
}

// Shell

#[test]
fn a_shell_shebang_if_then_and_quoted_variable_keep_their_kinds() {
    assert_bx_whole(
        "#!/usr/bin/env bash",
        bx_one(Lang::Shell, "#!/usr/bin/env bash"),
        TokenKind::Attribute,
    );
    let branch: Vec<TokenSpan> = bx_one(Lang::Shell, "if [ -f \"\x24FILE\" ]; then");
    assert_bx_kind_at(&branch, 0, TokenKind::Control);
    assert_bx_kind_at(&branch, 9, TokenKind::Variable);
    assert_bx_kind_at(&branch, 14, TokenKind::StringLit);
    assert_bx_kind_at(&branch, 19, TokenKind::Control);
}

#[test]
fn shell_dollar_quotes_close_on_the_same_line_and_resume_with_their_own_escape_rules() {
    assert!(lex_multiline_check(Lang::Shell, &["echo \x24'hello'"]) == lex_state_normal());
    let (state, spans) = bx_next(Lang::Shell, "echo \x24'it\\'s ok'", lex_state_normal());
    assert!(state == lex_state_normal());
    assert_bx_kind_at(&spans, 5, TokenKind::StringLit);
    assert_bx_kind_at(&spans, 9, TokenKind::Escape);
    assert!(lex_multiline_check(Lang::Shell, &["echo \x24'it", "\\'s ok'"]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Shell, &["echo \x24\"hello\\\"\""]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Shell, &["echo \x24\"open", "end\""]) == lex_state_normal());
    assert_bx_kind_at(
        bx_one(Lang::Shell, "\x24'\x24HOME'"),
        2,
        TokenKind::StringLit,
    );
    assert_bx_kind_at(
        bx_one(Lang::Shell, "\x24\"\x24HOME\""),
        2,
        TokenKind::Variable,
    );
}

#[test]
fn a_literal_shell_dollar_leaves_escaped_quotes_and_backslashes_for_the_quote_scanner() {
    assert!(lex_multiline_check(Lang::Shell, &["echo \x24\"\x24\\\"\""]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Shell, &["echo \"\x24\\\"\""]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Shell, &["echo \x24\"\x24\\\\\""]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Shell, &["echo \"\x24\\\\\""]) == lex_state_normal());
    let spans = bx_one(Lang::Shell, "echo \"\x24\\\"\"");
    assert_bx_kind_at(&spans, 6, TokenKind::StringLit);
    assert!(bx_kind_covers(&spans, 7, 9, TokenKind::Escape));
    assert_bx_kind_at(&spans, 9, TokenKind::StringLit);
}

#[test]
fn a_shell_quoted_string_continues_across_lines() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Shell, "echo \"hello ", lex_state_normal());
    assert!(st1.mode == LexMode::ShellDouble);
    assert_bx_kind_at(&sp1, 0, TokenKind::Keyword);
    assert_bx_kind_at(&sp1, 5, TokenKind::StringLit);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Shell, "\x24NAME world\"", st1);
    assert!(st2.mode == LexMode::Normal);
    assert_bx_kind_at(&sp2, 0, TokenKind::Variable);
    assert_bx_kind_at(&sp2, 5, TokenKind::StringLit);
    assert_bx_kind_at(&sp2, 10, TokenKind::StringLit);
    let (sq1, q1): (LexState, Vec<TokenSpan>) = bx_next(Lang::Shell, "'abc", lex_state_normal());
    assert!(sq1.mode == LexMode::ShellSingle);
    assert_bx_kind_at(&q1, 0, TokenKind::StringLit);
    let (sq2, q2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Shell, "def'", sq1);
    assert!(sq2.mode == LexMode::Normal);
    assert_bx_kind_at(&q2, 0, TokenKind::StringLit);
    assert_bx_kind_at(&q2, 3, TokenKind::StringLit);
}

#[test]
fn shell_heredocs_match_the_entire_quote_removed_word_after_horizontal_space() {
    for line in [
        "cat << EOF",
        "cat <<\t\\EOF",
        "cat <<E'O'F",
        "cat <<\"E\"OF # note",
    ] {
        let (open, _) = bx_next(Lang::Shell, line, lex_state_normal());
        assert!(open.heredoc_len == 3);
        let (body, spans) = bx_next(Lang::Shell, "EO", open);
        assert_bx_whole("EO", &spans, TokenKind::StringLit);
        let (done, end) = bx_next(Lang::Shell, "EOF", body);
        assert_bx_whole("EOF", &end, TokenKind::Tag);
        assert!(done == lex_state_normal());
    }
    assert!(
        lex_multiline_check(Lang::Shell, &["cat <<- \tEOF", "body", "\tEOF"]) == lex_state_normal()
    );
    assert!(
        lex_multiline_check(Lang::Shell, &["cat << E\\ OF", "body", "E OF"]) == lex_state_normal()
    );
    assert!(
        lex_multiline_check(Lang::Shell, &["cat << \"\\EOF\"", "body", "\\EOF"])
            == lex_state_normal()
    );
}

#[test]
fn shell_missing_words_and_arithmetic_shifts_are_distinct_from_empty_quoted_heredocs() {
    for line in [
        "cat <<",
        "cat <<-  ",
        "cat << # missing",
        "((1 << 2))",
        "((x<<n))",
        "cat <<< word",
    ] {
        let (state, _) = bx_next(Lang::Shell, line, lex_state_normal());
        assert!(state == lex_state_normal());
    }
    assert!(
        lex_multiline_check(Lang::Shell, &["x=\x24(( (1 + 2)", " << 2 ))"]) == lex_state_normal()
    );
    assert!(lex_multiline_check(Lang::Shell, &["cat << 2", "body"]).mode == LexMode::Heredoc);
    assert!(lex_multiline_check(Lang::Shell, &["cat <<''", "body"]).mode == LexMode::Heredoc);
    assert!(lex_multiline_check(Lang::Shell, &["cat <<''", "body", ""]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Shell, &["cat <<\"\"", ""]) == lex_state_normal());
}

#[test]
fn shell_subshells_and_nested_command_substitutions_keep_redirects_and_arithmetic_separate() {
    for start in ["((cd dir && make) || cat <<'EOF'", "msg=\x24(cat <<'EOF'"] {
        let (opened, _) = bx_next(Lang::Shell, start, lex_state_normal());
        let (body, spans) = bx_next(Lang::Shell, "it's literal", opened);
        assert!(body.mode == LexMode::Heredoc);
        assert_bx_whole("it's literal", &spans, TokenKind::StringLit);
        let (closed, _) = bx_next(Lang::Shell, "EOF", body);
        let (done, _) = bx_next(Lang::Shell, ")", closed);
        assert!(done == lex_state_normal());
    }
    assert!(
        lex_multiline_check(
            Lang::Shell,
            &["((cd dir && make) ||", "cat <<'EOF'", "body"]
        )
        .mode
            == LexMode::Heredoc
    );
    assert!(
        lex_multiline_check(Lang::Shell, &["((cat <<'EOF'", "it's literal"]).mode
            == LexMode::Heredoc
    );
    assert!(lex_multiline_check(Lang::Shell, &["((x << 2))"]) == lex_state_normal());
    assert!(
        lex_multiline_check(
            Lang::Shell,
            &["x=\x24(printf '%d\\n' \x24((", "1 << 2", ")))"]
        ) == lex_state_normal()
    );
    assert!(
        lex_multiline_check(Lang::Shell, &["x=\x24(( 1 + \x24(echo \")\") ))"])
            == lex_state_normal()
    );
    assert!(
        lex_multiline_check(
            Lang::Shell,
            &["x=\"\x24(cat <<EOF", "it's literal", "EOF", ")\""]
        ) == lex_state_normal()
    );
}

#[test]
fn shell_heredocs_swallow_their_body_until_the_delimiter() {
    let (h1, p1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Shell, "cat <<EOF", lex_state_normal());
    assert!(h1.depth == 1);
    assert!(h1.heredoc_len == 3);
    assert_bx_kind_at(&p1, 0, TokenKind::Function);
    assert_bx_kind_at(&p1, 4, TokenKind::Operator);
    let (h2, p2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Shell, "line one", h1);
    assert!(h2.mode == LexMode::Heredoc);
    assert!(bx_kind_covers(&p2, 0, 8, TokenKind::StringLit));
    let (h3, p3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Shell, "EOF", h2);
    assert!(h3 == lex_state_normal());
    assert_bx_whole("EOF", &p3, TokenKind::Tag);
    let (t1, r1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Shell, "cat <<-EOF", lex_state_normal());
    assert!(t1.delim == 1);
    assert!(t1.heredoc_len == 3);
    assert_bx_kind_at(&r1, 4, TokenKind::Operator);
    let (t2, r2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Shell, "\tinside", t1);
    assert!(bx_kind_covers(&r2, 0, 7, TokenKind::StringLit));
    let (t3, r3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Shell, "\tEOF", t2);
    assert!(t3 == lex_state_normal());
    assert_bx_kind_at(&r3, 0, TokenKind::Plain);
    assert_bx_kind_at(&r3, 3, TokenKind::Tag);
}

// SQL

#[test]
fn sql_keywords_parameters_and_null_keep_their_kinds() {
    let line: Vec<TokenSpan> = bx_one(Lang::Sql, "select id, name FROM users WHERE id = 1;");
    assert_bx_kind_at(&line, 0, TokenKind::Keyword);
    assert_bx_kind_at(&line, 16, TokenKind::Keyword);
    assert_bx_kind_at(&line, 27, TokenKind::Keyword);
    assert_bx_kind_at(&line, 33, TokenKind::Plain);
    assert_bx_kind_at(&line, 38, TokenKind::Number);
    let nulls: Vec<TokenSpan> = bx_one(Lang::Sql, "SELECT NULL");
    assert_bx_kind_at(&nulls, 0, TokenKind::Keyword);
    assert_bx_kind_at(&nulls, 7, TokenKind::Constant);
    let params: Vec<TokenSpan> = bx_one(Lang::Sql, "SELECT * FROM t WHERE id = :id AND name = ?;");
    assert_bx_kind_at(&params, 27, TokenKind::Variable);
    assert_bx_kind_at(&params, 42, TokenKind::Variable);
}

#[test]
fn sql_block_comments_and_single_quoted_strings_carry_across_lines() {
    assert!(
        lex_multiline_check(Lang::Sql, &["/* head", "body", "tail */ SELECT 1;"])
            == lex_state_normal()
    );
    let (q1, p1): (LexState, Vec<TokenSpan>) = bx_next(
        Lang::Sql,
        "INSERT INTO t VALUES ('it''s ",
        lex_state_normal(),
    );
    assert!(q1.mode == LexMode::SqlSingle);
    assert_bx_kind_at(&p1, 21, TokenKind::Punctuation);
    assert_bx_kind_at(&p1, 22, TokenKind::StringLit);
    let (q2, p2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Sql, "fine');", q1);
    assert!(q2.mode == LexMode::Normal);
    assert_bx_kind_at(&p2, 0, TokenKind::StringLit);
    assert_bx_kind_at(&p2, 4, TokenKind::StringLit);
    assert_bx_kind_at(&p2, 5, TokenKind::Punctuation);
}

#[test]
fn a_sql_e_string_protects_a_backslash_escaped_quote_and_a_backslash() {
    // `E'\''` is one escaped quote then the closing quote, not a doubled quote that runs on.
    let (estate, espans): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Sql, "SELECT E'\\'' AS c", lex_state_normal());
    assert!(estate == lex_state_normal());
    assert_bx_kind_at(&espans, 8, TokenKind::StringLit);
    assert_bx_kind_at(&espans, 9, TokenKind::Escape);
    assert_bx_kind_at(&espans, 11, TokenKind::StringLit);
    assert_bx_kind_at(&espans, 13, TokenKind::Keyword);
    let (lstate, lspans): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Sql, "SELECT e'a\\\\b' c", lex_state_normal());
    assert!(lstate == lex_state_normal());
    assert_bx_kind_at(&lspans, 10, TokenKind::Escape);
    assert_bx_kind_at(&lspans, 13, TokenKind::StringLit);
    assert_bx_kind_at(&lspans, 14, TokenKind::Plain);
    // The escape flag rides in `delim`, so a continued e-string keeps honoring backslashes.
    let (open, _): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Sql, "SELECT E'a\\", lex_state_normal());
    assert!(open.mode == LexMode::SqlSingle && open.delim == 1);
    let (closed, _): (LexState, Vec<TokenSpan>) = bx_next(Lang::Sql, "b';", open);
    assert!(closed == lex_state_normal());
    // The same bytes in an ordinary string are text: the quote closes it and a backslash is plain.
    let (plain, pspans): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Sql, "SELECT 'a\\' b", lex_state_normal());
    assert!(plain == lex_state_normal());
    assert_bx_kind_at(&pspans, 9, TokenKind::StringLit);
    let (escaped, _): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Sql, "SELECT E'a\\' b", lex_state_normal());
    assert!(escaped.mode == LexMode::SqlSingle);
}

#[test]
fn sql_dollar_quotes_swallow_every_line_until_the_matching_tag() {
    let (d1, p1): (LexState, Vec<TokenSpan>) = bx_next(
        Lang::Sql,
        "CREATE FUNCTION f() RETURNS int AS \x24\x24",
        lex_state_normal(),
    );
    assert!(d1.mode == LexMode::SqlDollar);
    assert_bx_kind_at(&p1, 0, TokenKind::Keyword);
    assert_bx_kind_at(&p1, 28, TokenKind::TypeName);
    assert_bx_kind_at(&p1, 35, TokenKind::StringLit);
    let (d2, p2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Sql, "SELECT 'x';", d1);
    assert!(d2.mode == LexMode::SqlDollar);
    assert!(bx_kind_covers(&p2, 0, 11, TokenKind::StringLit));
    let (d3, p3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Sql, "\x24\x24 LANGUAGE sql;", d2);
    assert!(d3 == lex_state_normal());
    assert_bx_kind_at(&p3, 0, TokenKind::StringLit);
    assert_bx_kind_at(&p3, 3, TokenKind::Plain);
}

// Makefile

#[test]
fn makefile_definitions_and_continuations_carry_the_same_state_through_skipped_lines() {
    assert!(
        lex_multiline_check(Lang::Makefile, &["define MSG", "hello \\", "endef"])
            == lex_state_normal()
    );
    assert!(
        lex_multiline_check(
            Lang::Makefile,
            &["OBJ := foo.o \\", "  bar.o \\", "  baz.o"]
        ) == lex_state_normal()
    );
    assert!(
        lex_multiline_check(Lang::Makefile, &["all: foo.o \\"]).mode == LexMode::MakeContinuation
    );
    assert!(
        lex_multiline_check(Lang::Makefile, &["undefine FOO \\"]).mode == LexMode::MakeContinuation
    );
    assert!(
        lex_multiline_check(Lang::Makefile, &["\x24(MACRO) \\"]).mode == LexMode::MakeContinuation
    );
    assert!(lex_multiline_check(Lang::Makefile, &["OBJ := a \\", ""]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Makefile, &["OBJ := a \\ "]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Makefile, &["OBJ := a \\\\"]) == lex_state_normal());
    let recipe = lex_multiline_check(Lang::Makefile, &["\techo \\", "  # comment \\"]);
    assert!(recipe.mode == LexMode::MakeRecipeContinuation);
    let (done, spans) = bx_next(Lang::Makefile, "define MSG", recipe);
    assert_bx_kind_at(&spans, 0, TokenKind::Function);
    assert!(done == lex_state_normal());
    assert!(lex_multiline_check(Lang::Makefile, &["\techo \\", ""]) == lex_state_normal());
}

#[test]
fn makefile_targets_assignments_and_conditionals_keep_their_kinds() {
    let rule: Vec<TokenSpan> = bx_one(Lang::Makefile, "all: main.o util.o");
    assert_bx_kind_at(&rule, 0, TokenKind::Function);
    assert_bx_kind_at(&rule, 3, TokenKind::Operator);
    assert_bx_kind_at(&rule, 5, TokenKind::Plain);
    let assign: Vec<TokenSpan> = bx_one(Lang::Makefile, "CC := clang");
    assert_bx_kind_at(&assign, 0, TokenKind::Variable);
    assert_bx_kind_at(&assign, 3, TokenKind::Operator);
    assert_bx_kind_at(&assign, 6, TokenKind::Plain);
    let cond: Vec<TokenSpan> = bx_one(Lang::Makefile, "ifeq (\x24(OS),Linux)");
    assert_bx_kind_at(&cond, 0, TokenKind::Control);
    assert_bx_kind_at(&cond, 6, TokenKind::Variable);
    assert_bx_kind_at(&cond, 12, TokenKind::Plain);
    assert_bx_whole(
        "# note",
        bx_one(Lang::Makefile, "# note"),
        TokenKind::Comment,
    );
}

#[test]
fn a_makefile_recipe_line_highlights_its_variable_references() {
    let recipe: Vec<TokenSpan> = bx_one(Lang::Makefile, "\t\x24(CC) \x24@ \x24<");
    assert_bx_kind_at(&recipe, 0, TokenKind::Plain);
    assert_bx_kind_at(&recipe, 1, TokenKind::Variable);
    assert_bx_kind_at(&recipe, 5, TokenKind::Variable);
    assert_bx_kind_at(&recipe, 7, TokenKind::Variable);
    assert_bx_kind_at(&recipe, 10, TokenKind::Variable);
}

// Dockerfile

#[test]
fn a_dockerfile_from_run_copy_flag_and_env_variable_keep_their_kinds() {
    let origin: Vec<TokenSpan> = bx_one(Lang::Dockerfile, "FROM rust:1.80 AS builder");
    assert_bx_kind_at(&origin, 0, TokenKind::Keyword);
    assert_bx_kind_at(&origin, 5, TokenKind::Plain);
    assert_bx_kind_at(&origin, 10, TokenKind::Number);
    let run: Vec<TokenSpan> = bx_one(Lang::Dockerfile, "RUN apt-get update && echo done");
    assert_bx_kind_at(&run, 0, TokenKind::Keyword);
    assert_bx_kind_at(&run, 19, TokenKind::Operator);
    assert_bx_kind_at(&run, 22, TokenKind::Plain);
    let copied: Vec<TokenSpan> = bx_one(Lang::Dockerfile, "COPY --from=builder /app /app");
    assert_bx_kind_at(&copied, 0, TokenKind::Keyword);
    assert_bx_kind_at(&copied, 5, TokenKind::Property);
    assert_bx_kind_at(&copied, 18, TokenKind::Property);
    let env: Vec<TokenSpan> = bx_one(Lang::Dockerfile, "ENV PATH=\x24PATH:/usr/bin");
    assert_bx_kind_at(&env, 0, TokenKind::Keyword);
    assert_bx_kind_at(&env, 9, TokenKind::Variable);
    assert_bx_kind_at(&env, 13, TokenKind::Variable);
    assert_bx_whole(
        "# note",
        bx_one(Lang::Dockerfile, "# note"),
        TokenKind::Comment,
    );
}

// Diff and INI

#[test]
fn every_diff_line_shape_maps_to_one_whole_line_span() {
    assert_bx_whole(
        "diff --git a/x b/x",
        bx_one(Lang::Diff, "diff --git a/x b/x"),
        TokenKind::Tag,
    );
    assert_bx_whole("--- a/x", bx_one(Lang::Diff, "--- a/x"), TokenKind::Tag);
    assert_bx_whole("+++ b/x", bx_one(Lang::Diff, "+++ b/x"), TokenKind::Tag);
    assert_bx_whole(
        "@@ -1,3 +1,4 @@",
        bx_one(Lang::Diff, "@@ -1,3 +1,4 @@"),
        TokenKind::DiffHunk,
    );
    assert_bx_whole("+added", bx_one(Lang::Diff, "+added"), TokenKind::DiffAdd);
    assert_bx_whole(
        "-removed",
        bx_one(Lang::Diff, "-removed"),
        TokenKind::DiffDel,
    );
    assert_bx_whole(" context", bx_one(Lang::Diff, " context"), TokenKind::Plain);
}

#[test]
fn ini_sections_properties_values_and_comments_keep_their_kinds() {
    assert_bx_whole("[section]", bx_one(Lang::Ini, "[section]"), TokenKind::Tag);
    let kv: Vec<TokenSpan> = bx_one(Lang::Ini, "key = value");
    assert_bx_kind_at(&kv, 0, TokenKind::Property);
    assert_bx_kind_at(&kv, 4, TokenKind::Operator);
    assert_bx_kind_at(&kv, 6, TokenKind::Plain);
    let num: Vec<TokenSpan> = bx_one(Lang::Ini, "name = 42");
    assert_bx_kind_at(&num, 7, TokenKind::Number);
    let yes: Vec<TokenSpan> = bx_one(Lang::Ini, "enabled = true");
    assert_bx_kind_at(&yes, 10, TokenKind::Constant);
    assert_bx_whole("# note", bx_one(Lang::Ini, "# note"), TokenKind::Comment);
    assert_bx_whole("; note", bx_one(Lang::Ini, "; note"), TokenKind::Comment);
}

// JSON

#[test]
fn json_keys_values_numbers_and_constants_keep_their_kinds() {
    let obj: Vec<TokenSpan> = bx_one(Lang::Json, "{\"key\": \"value\", \"n\": -1.5e+3}");
    assert_bx_kind_at(&obj, 0, TokenKind::Punctuation);
    assert_bx_kind_at(&obj, 1, TokenKind::Property);
    assert_bx_kind_at(&obj, 8, TokenKind::StringLit);
    assert_bx_kind_at(&obj, 22, TokenKind::Number);
    assert_bx_kind_at(&obj, 29, TokenKind::Punctuation);
    let arr: Vec<TokenSpan> = bx_one(Lang::Json, "[true, false, null]");
    assert_bx_kind_at(&arr, 1, TokenKind::Constant);
    assert_bx_kind_at(&arr, 7, TokenKind::Constant);
    assert_bx_kind_at(&arr, 14, TokenKind::Constant);
}

#[test]
fn json_string_escapes_are_their_own_escape_spans() {
    let obj: Vec<TokenSpan> = bx_one(Lang::Json, "{\"s\": \"a\\nb\"}");
    assert_bx_kind_at(&obj, 0, TokenKind::Punctuation);
    assert_bx_kind_at(&obj, 8, TokenKind::Escape);
    assert_bx_kind_at(&obj, 9, TokenKind::Escape);
    assert_bx_kind_at(&obj, 10, TokenKind::StringLit);
}

// YAML and TOML

#[test]
fn yaml_keys_scalars_numbers_booleans_and_anchors_keep_their_kinds() {
    let kv: Vec<TokenSpan> = bx_one(Lang::Yaml, "key: value");
    assert_bx_kind_at(&kv, 0, TokenKind::Property);
    assert_bx_kind_at(&kv, 3, TokenKind::Punctuation);
    assert_bx_kind_at(&kv, 5, TokenKind::Plain);
    assert_bx_whole("---", bx_one(Lang::Yaml, "---"), TokenKind::Tag);
    let yes: Vec<TokenSpan> = bx_one(Lang::Yaml, "enabled: true");
    assert_bx_kind_at(&yes, 9, TokenKind::Constant);
    let num: Vec<TokenSpan> = bx_one(Lang::Yaml, "count: 42");
    assert_bx_kind_at(&num, 7, TokenKind::Number);
    let anchor: Vec<TokenSpan> = bx_one(Lang::Yaml, "base: &anchor");
    assert_bx_kind_at(&anchor, 6, TokenKind::Variable);
    assert_bx_kind_at(&anchor, 12, TokenKind::Variable);
    assert_bx_whole("# note", bx_one(Lang::Yaml, "# note"), TokenKind::Comment);
}

#[test]
fn yaml_block_headers_require_a_value_position_and_at_most_one_sign_and_indent() {
    for line in [
        "run: echo hi |",
        "url: a >",
        "- echo | # pipe",
        "x: |0",
        "x: >12",
        "x: |+-",
        "x: >2+2",
    ] {
        let (state, _) = bx_next(Lang::Yaml, line, lex_state_normal());
        assert!(state == lex_state_normal());
    }
    for line in [
        "run: |-2 # literal",
        "- >9+\t# folded",
        "|",
        "key: &body >-",
        "run: &default-script |",
        "- - |",
        "--- - |",
        "? |",
    ] {
        let (state, _) = bx_next(Lang::Yaml, line, lex_state_normal());
        assert!(state.mode == LexMode::YamlScalar);
    }
}

#[test]
fn yaml_anchors_and_aliases_include_dashes_and_dots_up_to_a_flow_boundary() {
    let (state, anchor) = bx_next(Lang::Yaml, "&default-script |", lex_state_normal());
    assert!(state.mode == LexMode::YamlScalar);
    assert!(bx_kind_covers(&anchor, 0, 15, TokenKind::Variable));
    let alias = bx_one(Lang::Yaml, "[*default.anchor, x]");
    assert!(bx_kind_covers(&alias, 1, 16, TokenKind::Variable));
    assert_bx_kind_at(&alias, 16, TokenKind::Punctuation);
    assert!(lex_multiline_check(Lang::Yaml, &["- - |", "    body"]).mode == LexMode::YamlScalar);
}

#[test]
fn a_yaml_block_scalar_swallows_its_indented_lines() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) = bx_next(Lang::Yaml, "text: |", lex_state_normal());
    assert!(st1.mode == LexMode::YamlScalar);
    assert!(st1.delim == b'|');
    assert!(st1.depth == 0);
    assert_bx_kind_at(&sp1, 0, TokenKind::Property);
    assert_bx_kind_at(&sp1, 6, TokenKind::Punctuation);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Yaml, "  line one", st1);
    assert!(st2.mode == LexMode::YamlScalar);
    assert!(bx_kind_covers(&sp2, 0, 10, TokenKind::StringLit));
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Yaml, "next: 1", st2);
    assert!(st3 == lex_state_normal());
    assert_bx_kind_at(&sp3, 0, TokenKind::Property);
}

#[test]
fn toml_tables_properties_numbers_and_booleans_keep_their_kinds() {
    assert_bx_whole("[package]", bx_one(Lang::Toml, "[package]"), TokenKind::Tag);
    assert_bx_whole("[[bin]]", bx_one(Lang::Toml, "[[bin]]"), TokenKind::Tag);
    let kv: Vec<TokenSpan> = bx_one(Lang::Toml, "name = \"bbat\"");
    assert_bx_kind_at(&kv, 0, TokenKind::Property);
    assert_bx_kind_at(&kv, 5, TokenKind::Operator);
    assert_bx_kind_at(&kv, 7, TokenKind::StringLit);
    let edition: Vec<TokenSpan> = bx_one(Lang::Toml, "edition = 2021");
    assert_bx_kind_at(&edition, 10, TokenKind::Number);
    let debug: Vec<TokenSpan> = bx_one(Lang::Toml, "debug = true");
    assert_bx_kind_at(&debug, 8, TokenKind::Constant);
    let when: Vec<TokenSpan> = bx_one(Lang::Toml, "when = 1979-05-27");
    assert_bx_kind_at(&when, 7, TokenKind::Number);
}

#[test]
fn a_toml_literal_ends_at_the_first_apostrophe_without_escapes() {
    assert!(toml_literal_end(b"'a''b'", 0) == 3);
    assert!(toml_literal_end(b"'a\\'b'", 0) == 4);
    assert!(lex_multiline_check(Lang::Toml, &["x = 'a''''b"]).mode == LexMode::TripleString);
    assert!(lex_multiline_check(Lang::Toml, &["x = 'a''b'"]) == lex_state_normal());
}

#[test]
fn toml_only_counts_unescaped_quotes_toward_a_multiline_basic_string_close() {
    let open = lex_multiline_check(Lang::Toml, &["a = \"\"\"a\\\"\"\"", "b\\\"\"\""]);
    assert!(open.mode == LexMode::TripleString);
    for tail in ["\\\\\"\"\"", "\"\"\"\"", "\"\"\"\"\""] {
        let (done, spans) = bx_next(Lang::Toml, format!("{} # ok", tail), open);
        assert!(done == lex_state_normal());
        assert_bx_kind_at(&spans, tail.len() + 1, TokenKind::Comment);
    }
    assert!(lex_multiline_check(Lang::Toml, &["a = '''one", "\\'''"]) == lex_state_normal());
}

#[test]
fn toml_triple_quoted_strings_continue_across_lines_for_both_quote_styles() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Toml, "desc = \"\"\"first", lex_state_normal());
    assert!(st1.mode == LexMode::TripleString);
    assert_bx_kind_at(&sp1, 0, TokenKind::Property);
    assert_bx_kind_at(&sp1, 7, TokenKind::StringLit);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Toml, "second", st1);
    assert!(bx_kind_covers(&sp2, 0, 6, TokenKind::StringLit));
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Toml, "third\"\"\"", st2);
    assert!(st3 == lex_state_normal());
    assert_bx_kind_at(&sp3, 5, TokenKind::StringLit);
    let literal: Vec<TokenSpan> = bx_one(Lang::Toml, "lit = '''text'''");
    assert_bx_kind_at(&literal, 6, TokenKind::StringLit);
    assert_bx_kind_at(&literal, 13, TokenKind::StringLit);
}

// Markdown

#[test]
fn markdown_headings_inline_code_bold_links_and_rules_keep_their_kinds() {
    assert_bx_whole(
        "# Heading",
        bx_one(Lang::Markdown, "# Heading"),
        TokenKind::Heading,
    );
    assert_bx_whole("`code`", bx_one(Lang::Markdown, "`code`"), TokenKind::Link);
    let bold: Vec<TokenSpan> = bx_one(Lang::Markdown, "**bold**");
    assert_bx_kind_at(&bold, 0, TokenKind::Keyword);
    assert_bx_kind_at(&bold, 7, TokenKind::Keyword);
    let link: Vec<TokenSpan> = bx_one(Lang::Markdown, "[link](url)");
    assert_bx_kind_at(&link, 0, TokenKind::Link);
    assert_bx_kind_at(&link, 10, TokenKind::Link);
    assert_bx_whole("---", bx_one(Lang::Markdown, "---"), TokenKind::Punctuation);
    assert_bx_whole(
        "> quoted",
        bx_one(Lang::Markdown, "> quoted"),
        TokenKind::Comment,
    );
}

#[test]
fn a_line_of_unclosed_markdown_brackets_reaches_end_of_line_once() {
    // 40,000 `[` with no `]` anywhere used to rescan the tail once per bracket (O(n^2) on a 100k
    // row); the cached close makes one scan serve every bracket, so each row below is one span.
    let opens: String = "[".repeat(40_000);
    assert_bx_whole(&opens, bx_one(Lang::Markdown, &opens), TokenKind::Plain);
    let images: String = "![".repeat(40_000);
    assert_bx_whole(&images, bx_one(Lang::Markdown, &images), TokenKind::Plain);
    // A `]` that closes a non-link is stepped over, and the next bracket still finds its own close.
    let mixed: Vec<TokenSpan> = bx_one(Lang::Markdown, "[a] [b](c) [d]");
    assert_bx_kind_at(&mixed, 1, TokenKind::Plain);
    assert_bx_kind_at(&mixed, 5, TokenKind::Link);
    assert_bx_kind_at(&mixed, 12, TokenKind::Plain);
}

#[test]
fn unclosed_markdown_inline_link_paren_stays_plain_and_scans_linearly() {
    assert_bx_whole(
        "[text](url",
        bx_one(Lang::Markdown, "[text](url"),
        TokenKind::Plain,
    );
    assert_bx_whole(
        "![alt](url",
        bx_one(Lang::Markdown, "![alt](url"),
        TokenKind::Plain,
    );
    assert_bx_whole("[a](", bx_one(Lang::Markdown, "[a]("), TokenKind::Plain);
    let after: Vec<TokenSpan> = bx_one(Lang::Markdown, "[a](b) [c](d");
    assert_bx_kind_at(&after, 0, TokenKind::Link);
    assert_bx_kind_at(&after, 5, TokenKind::Link);
    assert_bx_kind_at(&after, 7, TokenKind::Plain);
    assert_bx_kind_at(&after, 11, TokenKind::Plain);
    let styled: Vec<TokenSpan> = bx_one(Lang::Markdown, "[a](**bold**");
    assert_bx_kind_at(&styled, 0, TokenKind::Plain);
    assert_bx_kind_at(&styled, 6, TokenKind::Keyword);
    let many_open: String = format!("{}]({}", "[".repeat(40_000), "a".repeat(40_000));
    assert_bx_whole(
        &many_open,
        bx_one(Lang::Markdown, &many_open),
        TokenKind::Plain,
    );
}

#[test]
fn markdown_rejects_backticks_in_backtick_fence_info_only() {
    let (state, spans) = bx_next(Lang::Markdown, "```code```", lex_state_normal());
    assert!(state == lex_state_normal());
    assert_bx_whole("```code```", &spans, TokenKind::Link);
    assert!(lex_multiline_check(Lang::Markdown, &["  ```js `info"]) == lex_state_normal());
    assert!(
        lex_multiline_check(Lang::Markdown, &["~~~js `info"])
            .fence
            .is_some()
    );
}

#[test]
fn a_rust_fence_inside_markdown_dispatches_to_the_rust_lexer() {
    let st: LexState = lex_multiline_check(Lang::Markdown, &["```rust", "fn main() {}", "```"]);
    assert!(st == lex_state_normal());
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Markdown, "```rust", lex_state_normal());
    assert!(
        st1.fence
            == Some(Fence {
                lang: Lang::Rust,
                delim: b'`',
                width: 3
            })
    );
    assert_bx_kind_at(&sp1, 0, TokenKind::Comment);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Markdown, "fn main() {}", st1);
    assert_bx_kind_at(&sp2, 0, TokenKind::Keyword);
    assert_bx_kind_at(&sp2, 3, TokenKind::Function);
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Markdown, "```", st2);
    assert!(st3 == lex_state_normal());
    assert_bx_kind_at(&sp3, 0, TokenKind::Comment);
}

#[test]
fn a_python_tilde_fence_dispatches_to_the_python_lexer() {
    let (st1, sp1): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Markdown, "~~~py", lex_state_normal());
    assert!(
        st1.fence
            == Some(Fence {
                lang: Lang::Python,
                delim: b'~',
                width: 3
            })
    );
    assert_bx_kind_at(&sp1, 0, TokenKind::Comment);
    let (st2, sp2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Markdown, "def f():", st1);
    assert_bx_kind_at(&sp2, 0, TokenKind::Keyword);
    assert_bx_kind_at(&sp2, 4, TokenKind::Function);
    let (st3, sp3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Markdown, "~~~", st2);
    assert!(st3 == lex_state_normal());
    assert_bx_kind_at(&sp3, 0, TokenKind::Comment);
}

#[test]
fn range_skipping_inside_a_markdown_fence_preserves_the_embedded_lexer() {
    let open: LexState = lex_multiline_check(Lang::Markdown, &["```rs", "/* outer", "/* inner */"]);
    assert!(open.mode == LexMode::BlockComment);
    let (st, tokens) = bx_next(Lang::Markdown, "end */ fn f() {}", open);
    assert_bx_kind_at(&tokens, 0, TokenKind::Comment);
    assert_bx_kind_at(&tokens, 7, TokenKind::Keyword);
    assert!(st.mode == LexMode::Normal);
    let (closed, _) = bx_next(Lang::Markdown, "```", st);
    assert!(closed == lex_state_normal());

    let shell: LexState = lex_multiline_check(Lang::Markdown, &["~~~console", "cat <<EOF", "body"]);
    assert!(shell.mode == LexMode::Heredoc);
    let (_, delimiter) = bx_next(Lang::Markdown, "EOF", shell);
    assert_bx_whole("EOF", &delimiter, TokenKind::Tag);
}

#[test]
fn markdown_an_inline_code_span_closes_on_a_backtick_run_of_its_own_width() {
    assert_bx_whole("`x`", bx_one(Lang::Markdown, "`x`"), TokenKind::Link);
    let inline: Vec<TokenSpan> = bx_one(Lang::Markdown, "Some `code` here.");
    assert!(inline.len() == 3);
    assert_bx_kind_at(&inline, 0, TokenKind::Plain);
    assert_bx_kind_at(&inline, 5, TokenKind::Link);
    assert_bx_kind_at(&inline, 10, TokenKind::Link);
    assert_bx_kind_at(&inline, 11, TokenKind::Plain);
    let two: Vec<TokenSpan> = bx_one(Lang::Markdown, "`a` b `c`");
    assert!(two.len() == 3);
    assert_bx_kind_at(&two, 0, TokenKind::Link);
    assert_bx_kind_at(&two, 3, TokenKind::Plain);
    assert_bx_kind_at(&two, 6, TokenKind::Link);
    assert!(span_kind_at(&two, 9).is_none());
}

#[test]
fn markdown_inline_code_skips_longer_runs_and_fences_require_fewer_than_four_spaces() {
    let spans = bx_one(Lang::Markdown, "`a `` b` tail");
    assert!(bx_kind_covers(&spans, 0, 8, TokenKind::Link));
    assert_bx_kind_at(&spans, 8, TokenKind::Plain);
    let longer = bx_one(Lang::Markdown, "`a ``` b` tail");
    assert!(bx_kind_covers(&longer, 0, 9, TokenKind::Link));
    assert_bx_kind_at(&longer, 9, TokenKind::Plain);
    assert!(lex_multiline_check(Lang::Markdown, &["    ```"]) == lex_state_normal());
    assert!(lex_multiline_check(Lang::Markdown, &["\t~~~"]) == lex_state_normal());
    assert!(
        lex_multiline_check(Lang::Markdown, &["   ```", "    ```"])
            .fence
            .is_some()
    );
}

#[test]
fn markdown_a_double_backtick_span_swallows_the_single_ticks_inside_it() {
    let wide: Vec<TokenSpan> = bx_one(Lang::Markdown, "``double `ticks` ``");
    assert!(wide.len() == 1);
    assert!(bx_kind_covers(&wide, 0, 19, TokenKind::Link));
}

#[test]
fn markdown_an_unmatched_backtick_run_runs_to_the_end_of_its_line() {
    assert_bx_whole("`lone", bx_one(Lang::Markdown, "`lone"), TokenKind::Link);
    let trailing: Vec<TokenSpan> = bx_one(Lang::Markdown, "a `b` `c");
    assert!(trailing.len() == 4);
    assert_bx_kind_at(&trailing, 0, TokenKind::Plain);
    assert_bx_kind_at(&trailing, 2, TokenKind::Link);
    assert_bx_kind_at(&trailing, 5, TokenKind::Plain);
    assert_bx_kind_at(&trailing, 6, TokenKind::Link);
}

// plaintext and the edges every lexer shares

#[test]
fn plaintext_is_one_plain_span_even_for_a_very_long_line() {
    assert_bx_whole(
        "hello world",
        bx_one(Lang::Plaintext, "hello world"),
        TokenKind::Plain,
    );
    let mut long = String::new();
    let mut i: usize = 0;
    while i < 500 {
        long.push('a');
        i += 1;
    }
    assert!(long.len() == 500);
    let spans: Vec<TokenSpan> = bx_one(Lang::Plaintext, long);
    assert!(spans.len() == 1);
    assert!(span_kind_at(&spans, 499) == Some(TokenKind::Plain));
}

#[test]
fn utf_8_bytes_inside_strings_comments_and_identifiers_stay_whole() {
    let text: Vec<TokenSpan> = bx_one(Lang::Rust, "let s = \"héllo\";");
    assert_bx_kind_at(&text, 8, TokenKind::StringLit);
    assert_bx_kind_at(&text, 11, TokenKind::StringLit);
    assert_bx_kind_at(&text, 14, TokenKind::StringLit);
    let comment: Vec<TokenSpan> = bx_one(Lang::Rust, "// héllo");
    assert_bx_kind_at(&comment, 4, TokenKind::Comment);
    assert_bx_kind_at(&comment, 5, TokenKind::Comment);
    let ident: Vec<TokenSpan> = bx_one(Lang::Rust, "let café = 1;");
    assert_bx_kind_at(&ident, 4, TokenKind::Plain);
    assert_bx_kind_at(&ident, 7, TokenKind::Plain);
    assert_bx_kind_at(&ident, 8, TokenKind::Plain);
}

#[test]
fn unterminated_constructs_leave_their_multi_line_state_open() {
    let (cst, csp): (LexState, Vec<TokenSpan>) = bx_next(Lang::C, "\"open\\", lex_state_normal());
    assert!(cst.mode == LexMode::CString);
    assert_bx_kind_at(&csp, 5, TokenKind::Escape);
    let (rst, rsp): (LexState, Vec<TokenSpan>) = bx_next(Lang::Rust, "/* open", lex_state_normal());
    assert!(rst.mode == LexMode::BlockComment);
    assert!(rst.depth == 1);
    assert_bx_kind_at(&rsp, 0, TokenKind::Comment);
    let (pst, psp): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Python, "\"\"\"open", lex_state_normal());
    assert!(pst.mode == LexMode::TripleString);
    assert!(pst.delim == b'"');
    assert_bx_kind_at(&psp, 0, TokenKind::StringLit);
    let (sst, ssp): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::Sql, "\x24\x24open", lex_state_normal());
    assert!(sst.mode == LexMode::SqlDollar);
    assert_bx_kind_at(&ssp, 0, TokenKind::StringLit);
    let (jst, jsp): (LexState, Vec<TokenSpan>) =
        bx_next(Lang::JavaScript, "`open", lex_state_normal());
    assert!(jst.mode == LexMode::Template);
    assert_bx_kind_at(&jsp, 0, TokenKind::StringLit);
    let (hst, hsp): (LexState, Vec<TokenSpan>) = bx_next(Lang::Html, "<div", lex_state_normal());
    assert!(hst.mode == LexMode::MarkupTag);
    assert_bx_kind_at(&hsp, 1, TokenKind::Tag);
}

#[test]
fn ini_signed_numbers_terminate_and_highlight_as_number() {
    let neg: Vec<TokenSpan> = bx_one(Lang::Ini, "PORT=-1");
    assert!(bx_kind_covers(&neg, 0, 4, TokenKind::Property));
    assert_bx_kind_at(&neg, 4, TokenKind::Operator);
    assert!(bx_kind_covers(&neg, 5, 7, TokenKind::Number));
    let pos: Vec<TokenSpan> = bx_one(Lang::Ini, "OFFSET=+42");
    assert!(bx_kind_covers(&pos, 0, 6, TokenKind::Property));
    assert_bx_kind_at(&pos, 6, TokenKind::Operator);
    assert!(bx_kind_covers(&pos, 7, 10, TokenKind::Number));
    let flt: Vec<TokenSpan> = bx_one(Lang::Ini, "TEMP=-3.14e-2");
    assert!(bx_kind_covers(&flt, 5, 13, TokenKind::Number));
    let hex: Vec<TokenSpan> = bx_one(Lang::Ini, "MASK=-0xFF");
    assert!(bx_kind_covers(&hex, 5, 10, TokenKind::Number));
    let word: Vec<TokenSpan> = bx_one(Lang::Ini, "FLAG=-alpha");
    assert!(bx_kind_covers(&word, 0, 4, TokenKind::Property));
    assert_bx_kind_at(&word, 4, TokenKind::Operator);
    assert_bx_kind_at(&word, 6, TokenKind::Plain);
}

#[test]
fn rust_raw_identifiers_match_blood_while_keeping_raw_strings_intact() {
    assert_bx_whole("r#type", bx_one(Lang::Rust, "r#type"), TokenKind::Plain);
    assert_bx_whole("r#match", bx_one(Lang::Rust, "r#match"), TokenKind::Plain);
    assert_bx_whole("r#_", bx_one(Lang::Rust, "r#_"), TokenKind::Plain);
    assert_bx_whole("r#Type", bx_one(Lang::Rust, "r#Type"), TokenKind::TypeName);
    assert!(bx_kind_covers(
        bx_one(Lang::Rust, "r#fn()"),
        0,
        4,
        TokenKind::Function
    ));
    assert_bx_whole(
        "r#\"hi\"#",
        bx_one(Lang::Rust, "r#\"hi\"#"),
        TokenKind::StringLit,
    );
    assert_bx_whole(
        "r##\"hi\"##",
        bx_one(Lang::Rust, "r##\"hi\"##"),
        TokenKind::StringLit,
    );
    // Blood retains identical raw-identifier behavior.
    assert_bx_whole("r#type", bx_one(Lang::Blood, "r#type"), TokenKind::Plain);
    // C does not have r# raw identifiers.
    let c_sp: Vec<TokenSpan> = bx_one(Lang::C, "r#type");
    assert!(c_sp.len() > 1 && span_kind_at(&c_sp, 0) == Some(TokenKind::Plain));
}

#[test]
fn cfamily_char_literals_decode_multi_byte_utf_8_cleanly_and_reject_invalid_sequences() {
    assert_bx_whole("'é'", bx_one(Lang::C, "'é'"), TokenKind::StringLit);
    assert_bx_whole("'中'", bx_one(Lang::Cpp, "'中'"), TokenKind::StringLit);
    assert_bx_whole("'😀'", bx_one(Lang::Go, "'😀'"), TokenKind::StringLit);
    let expr: Vec<TokenSpan> = bx_one(Lang::C, "char32_t c = 'é';");
    assert!(bx_kind_covers(&expr, 13, 17, TokenKind::StringLit));
    assert_bx_kind_at(&expr, 17, TokenKind::Punctuation);
    // C++ digit separator still does not start a char literal.
    let sep: Vec<TokenSpan> = bx_one(Lang::Cpp, "1'000");
    assert!(span_kind_at(&sep, 1) != Some(TokenKind::StringLit));
    // Direct boundary and malformed UTF-8 checks on cfam_skip_char.
    assert!(cfam_skip_char(&[0x27, 0xC3, 0xA9, 0x27], 0) == 4);
    assert!(cfam_skip_char(&[0x27, 0xE4, 0xB8, 0xAD, 0x27], 0) == 5);
    assert!(cfam_skip_char(&[0x27, 0xF0, 0x9F, 0x98, 0x80, 0x27], 0) == 6);
    // Truncated at EOF or before closing quote, stray continuation, overlong, surrogate.
    assert!(cfam_skip_char(&[0x27, 0xC3], 0) == 1);
    assert!(cfam_skip_char(&[0x27, 0xC3, 0x27], 0) == 1);
    assert!(cfam_skip_char(&[0x27, 0xE4, 0xB8, 0x27], 0) == 1);
    assert!(cfam_skip_char(&[0x27, 0x80, 0x27], 0) == 1);
    assert!(cfam_skip_char(&[0x27, 0xC0, 0xAF, 0x27], 0) == 1);
    assert!(cfam_skip_char(&[0x27, 0xED, 0xA0, 0x80, 0x27], 0) == 1);
    // Unterminated multi-byte literal and multi-scalar contents return at + 1.
    assert!(cfam_skip_char(&[0x27, 0xC3, 0xA9], 0) == 1);
    assert!(cfam_skip_char(&[0x27, 0xC3, 0xA9, 0x61, 0x27], 0) == 1);
    assert!(cfam_skip_char(&[0x27, 0xC3, 0xA9, 0xC3, 0xA9, 0x27], 0) == 1);
}

#[test]
fn python_raw_single_line_strings_emit_stringlit_for_escapes_preserve_quote_protection_and_keep_raw_across_continuations()
 {
    assert_bx_whole(
        "r\"\\n\"",
        bx_one(Lang::Python, "r\"\\n\""),
        TokenKind::StringLit,
    );
    assert_bx_whole(
        "r'\\''",
        bx_one(Lang::Python, "r'\\''"),
        TokenKind::StringLit,
    );
    assert_bx_whole(
        "r'\\\\'",
        bx_one(Lang::Python, "r'\\\\'"),
        TokenKind::StringLit,
    );
    assert_bx_whole(
        "r\"a\\\"\"",
        bx_one(Lang::Python, "r\"a\\\"\""),
        TokenKind::StringLit,
    );
    assert_bx_whole(
        "rf\"\\d+\"",
        bx_one(Lang::Python, "rf\"\\d+\""),
        TokenKind::StringLit,
    );
    assert_bx_whole(
        "R'\\t'",
        bx_one(Lang::Python, "R'\\t'"),
        TokenKind::StringLit,
    );
    // Backslash still protects the quote in r"\" so a following token stays inside the string, and r'\'' closes before comment.
    assert_bx_whole(
        "r\"\\\" + x",
        bx_one(Lang::Python, "r\"\\\" + x"),
        TokenKind::StringLit,
    );
    let after_q: Vec<TokenSpan> = bx_one(Lang::Python, "r'\\'' # ok");
    assert!(bx_kind_covers(&after_q, 0, 5, TokenKind::StringLit));
    assert_bx_kind_at(&after_q, 6, TokenKind::Comment);
    // Multi-line raw continuation preserves raw in state.extra across PyString lines.
    let (r1, p1): (LexState, Vec<TokenSpan>) = bx_next(Lang::Python, "r\"a\\", lex_state_normal());
    assert!(r1.mode == LexMode::PyString && r1.delim == b'"' && r1.extra == 1u32);
    assert_bx_whole("r\"a\\", &p1, TokenKind::StringLit);
    let (r2, p2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Python, "b\\n\\", r1);
    assert!(r2.mode == LexMode::PyString && r2.extra == 1u32);
    assert_bx_whole("b\\n\\", &p2, TokenKind::StringLit);
    let (r3, p3): (LexState, Vec<TokenSpan>) = bx_next(Lang::Python, "c\\t\" + x", r2);
    assert!(r3 == lex_state_normal());
    assert!(bx_kind_covers(&p3, 0, 4, TokenKind::StringLit));
    assert_bx_kind_at(&p3, 5, TokenKind::Operator);
    assert!(
        lex_multiline_check(Lang::Python, &["r\"a\\", "b\\n\\", "c\\t\" + x"])
            == lex_state_normal()
    );
    // Non-raw continuation still emits Escape and keeps extra == 0.
    let (n1, _): (LexState, Vec<TokenSpan>) = bx_next(Lang::Python, "\"a\\", lex_state_normal());
    assert!(n1.mode == LexMode::PyString && n1.extra == 0u32);
    let (n2, np2): (LexState, Vec<TokenSpan>) = bx_next(Lang::Python, "b\\n\"", n1);
    assert!(n2 == lex_state_normal());
    assert_bx_kind_at(&np2, 1, TokenKind::Escape);
}

#[test]
fn fast_lut_helpers_match_across_simd_window_boundaries_and_bitmasks() {
    // is_ascii_punct10 covers exact 10 chars across all 256 byte values.
    let mut punct_count: usize = 0;
    let mut b: usize = 0;
    while b < 256 {
        let c: u8 = b as u8;
        let want: bool = c == b'('
            || c == b')'
            || c == b','
            || c == b'.'
            || c == b':'
            || c == b';'
            || c == b'['
            || c == b']'
            || c == b'{'
            || c == b'}';
        assert!(is_ascii_punct10(c) == want);
        if want {
            punct_count += 1
        }
        b += 1;
    }
    assert!(punct_count == 10);

    // slice_eq_b / slice_starts_b across 0..20 byte lengths.
    let s: &[u8] = b"abcdefghijklmnopqrst";
    assert!(slice_eq_b(s, 0, 0, b""));
    assert!(slice_eq_b(s, 0, 1, b"a") && !slice_eq_b(s, 0, 1, b"b"));
    assert!(slice_eq_b(s, 0, 2, b"ab") && !slice_eq_b(s, 0, 2, b"ac"));
    assert!(slice_eq_b(s, 0, 3, b"abc") && !slice_eq_b(s, 0, 3, b"abd"));
    assert!(slice_eq_b(s, 0, 4, b"abcd") && !slice_eq_b(s, 0, 4, b"abce"));
    assert!(slice_eq_b(s, 0, 5, b"abcde") && !slice_eq_b(s, 0, 5, b"abcdf"));
    assert!(slice_eq_b(s, 0, 8, b"abcdefgh") && !slice_eq_b(s, 0, 8, b"abcdefgi"));
    assert!(slice_eq_b(s, 0, 9, b"abcdefghi") && !slice_eq_b(s, 0, 9, b"abcdefghj"));
    assert!(
        slice_eq_b(s, 0, 16, b"abcdefghijklmnop") && !slice_eq_b(s, 0, 16, b"abcdefghijklmnoq")
    );
    assert!(
        slice_eq_b(s, 0, 20, b"abcdefghijklmnopqrst")
            && !slice_eq_b(s, 0, 20, b"abcdefghijklmnopqrsu")
    );
    assert!(!slice_eq_b(s, 0, 3, b"ab"));
    assert!(slice_starts_b(s, 17, b"rst") && !slice_starts_b(s, 18, b"rst"));

    // find_byte_fast / find_nl_fast at exact 16/32/48/64 boundaries.
    let lens: [usize; 12] = [0, 1, 15, 16, 17, 31, 32, 33, 47, 48, 63, 65];
    for n in lens {
        let mut buf: Vec<u8> = vec![];
        let mut k: usize = 0;
        while k < n {
            buf.push(b'x');
            k += 1
        }
        assert!(find_byte_fast(&buf, 0, n, b'\n') == n);
        let mut pos: usize = 0;
        while pos < n {
            buf[pos] = b'\n';
            assert!(find_byte_fast(&buf, 0, n, b'\n') == pos);
            assert!(find_byte_fast(&buf, pos + 1, n, b'\n') == n);
            buf[pos] = b'x';
            pos += 1;
        }
        assert!(is_ascii_printable(&buf[..n]));
        if n > 0 {
            buf[0] = 0x1F;
            assert!(!is_ascii_printable(&buf[..n]));
            buf[0] = 0x7F;
            assert!(!is_ascii_printable(&buf[..n]));
            buf[0] = 0x80;
            assert!(!is_ascii_printable(&buf[..n]));
            buf[0] = b'x';
            buf[n - 1] = 0x09;
            assert!(!is_ascii_printable(&buf[..n]));
            buf[n - 1] = b'~';
            assert!(is_ascii_printable(&buf[..n]));
        }
    }

    // scan_dec_fast delegates floats, underscores, radixes, and suffixes to scan_number.
    assert!(scan_dec_fast(b"42+1", 0, 4) == 2);
    assert!(scan_dec_fast(b"3.14e-2;", 0, 8) == scan_number(b"3.14e-2", 0));
    assert!(scan_dec_fast(b"0xFF_u64 ", 0, 9) == scan_number(b"0xFF_u64", 0));
    assert!(scan_dec_fast(b"1_000 ", 0, 6) == scan_number(b"1_000", 0));

    // scan_str_simple handles empty, simple, escaped (0), and unclosed (0).
    assert!(scan_str_simple(b"\"\"", 0, 2, b'"') == 2);
    assert!(scan_str_simple(b"\"hi\"x", 0, 5, b'"') == 4);
    assert!(scan_str_simple(b"\"a\\\"b\"", 0, 6, b'"') == 0);
    assert!(scan_str_simple(b"\"open", 0, 5, b'"') == 0);
}

#[test]
fn packed_keyword_tables_preserve_case_folding_makefile_oneshell_and_unreachable_quirks() {
    // SQL mixed-case keywords and unreachable BOOL quirk (stays Plain).
    let sql_s: &[u8] = b"as SeLeCt TrAnSaCtIoN bool BOOL";
    assert!(sql_ident_kind(sql_s, 0, 2) == TokenKind::Keyword);
    assert!(sql_ident_kind(sql_s, 3, 9) == TokenKind::Keyword);
    assert!(sql_ident_kind(sql_s, 10, 21) == TokenKind::Keyword);
    assert!(sql_ident_kind(sql_s, 22, 26) == TokenKind::Plain);
    assert!(sql_ident_kind(sql_s, 27, 31) == TokenKind::Plain);

    // Dockerfile instructions across lengths and case folding.
    assert!(lx_docker_instr(b"as", 0, 2));
    assert!(lx_docker_instr(b"from", 0, 4));
    assert!(lx_docker_instr(b"ENTRYPOINT", 0, 10));
    assert!(lx_docker_instr(b"HealthCheck", 0, 11));
    assert!(!lx_docker_instr(b"EXPOSX", 0, 6));

    // Makefile directives including 9-byte .ONESHELL and 21-byte .EXPORT_ALL_VARIABLES.
    assert!(mk_directive_kind(b".ONESHELL", 0, 9) == TokenKind::Keyword);
    assert!(mk_directive_kind(b".DEFAULT", 0, 8) == TokenKind::Keyword);
    assert!(mk_directive_kind(b"-include", 0, 8) == TokenKind::Keyword);
    assert!(mk_directive_kind(b".SECONDEXPANSION", 0, 16) == TokenKind::Keyword);
    assert!(mk_directive_kind(b".EXPORT_ALL_VARIABLES", 0, 21) == TokenKind::Keyword);
    assert!(mk_directive_kind(b"ifndef", 0, 6) == TokenKind::Control);
    assert!(mk_directive_kind(b".PHONYX", 0, 7) == TokenKind::Plain);

    // YAML constants folded without allocation.
    assert!(lx_yaml_const(b"No", 0, 2) && lx_yaml_const(b"ON", 0, 2));
    assert!(
        lx_yaml_const(b"yEs", 0, 3) && lx_yaml_const(b"NIL", 0, 3) && lx_yaml_const(b"off", 0, 3)
    );
    assert!(lx_yaml_const(b"True", 0, 4) && lx_yaml_const(b"NULL", 0, 4));
    assert!(lx_yaml_const(b"FaLsE", 0, 5));
    assert!(!lx_yaml_const(b"maybe", 0, 5));

    // Unreachable mismatched-length C-family/shell keywords remain non-keyword for parity.
    assert!(cfam_kw_c(b"EOF", 0, 3) == TokenKind::Plain);
    assert!(
        cfam_kw_cpp(b"map", 0, 3) == TokenKind::Plain
            && cfam_kw_cpp(b"thread", 0, 6) == TokenKind::Plain
    );
    assert!(cfam_kw_go(b"iota", 0, 4) == TokenKind::Plain);
    assert!(cfam_kw_zig(b"await", 0, 5) == TokenKind::Plain);
    assert!(
        cfam_kw_java(b"List", 0, 4) == TokenKind::Plain
            && cfam_kw_java(b"Double", 0, 6) == TokenKind::Plain
    );
    assert!(cfam_kw_java(b"requires", 0, 8) == TokenKind::Plain);
    assert!(cfam_kw_blood(b"_", 0, 1) == TokenKind::Keyword);
    assert!(cfam_classify_ident(Lang::Blood, b"_", 0, 1) == TokenKind::Keyword);

    // lx_state_stays_normal tightened guards.
    assert!(lx_state_stays_normal(
        Lang::Blood,
        b"let s = \"hello\" /* not block */"
    ));
    assert!(!lx_state_stays_normal(Lang::Blood, b"let r = r\"raw"));
    assert!(!lx_state_stays_normal(Lang::Blood, b"let r = r##\"raw"));
    assert!(lx_state_stays_normal(
        Lang::Rust,
        b"let x = 1 // \"not a string\""
    ));
    assert!(!lx_state_stays_normal(Lang::Rust, b"let x = \"str\" // ok"));
    assert!(!lx_state_stays_normal(Lang::Rust, b"let x = /* block */ 1"));
    assert!(lx_state_stays_normal(Lang::Go, b"x := 1 // `not raw`"));
    assert!(!lx_state_stays_normal(Lang::Go, b"x := `raw`"));

    // Markdown 32-byte SIMD skip stops at marker bytes at indices 31, 32, and 33.
    for at in [31, 32, 33] {
        let mut md: Vec<u8> = vec![];
        let mut k: usize = 0;
        while k < at {
            md.push(b'a');
            k += 1
        }
        md.push(b'`');
        md.push(b'x');
        md.push(b'`');
        let mut spans: Vec<TokenSpan> = vec![];
        let mut st: LexState = lex_state_normal();
        lex_markdown_line(&md, &mut st, &mut spans);
        assert!(bx_kind_covers(&spans, at, at + 3, TokenKind::Link));
    }
}

#[test]
fn lx_state_stays_normal_rejects_after_char_quote_or_c_include_and_lut_guards_u64_max() {
    // C/C++ angled #include and escaped char literals before // must not skip state tracking.
    let inc_blk: &[u8] = b"#include <dir//hdr.h> /*";
    let inc_str: &[u8] = b"#include <dir//hdr.h> \"a\\";
    let chr_blk: &[u8] = b"'\\//' /*";
    let rust_raw: &[u8] = b"'\\//' r#\"";
    let go_raw: &[u8] = b"'\\//' `";
    let java_txt: &[u8] = b"'\\//' \"\"\"";
    for lang in [Lang::C, Lang::Cpp] {
        assert!(!lx_state_stays_normal(lang, inc_blk));
        assert!(!lx_state_stays_normal(lang, inc_str));
        assert!(!lx_state_stays_normal(lang, chr_blk));
        assert!(!lx_state_stays_normal(lang, b"x < 1 // y"));
        assert!(!lx_state_stays_normal(lang, b"#define X // y"));
        assert!(lx_state_stays_normal(lang, b"int x = 1; // ok /*"));
        assert!(lx_state_stays_normal(lang, b"// col 0 /*"));
    }
    for lang in [Lang::Rust, Lang::Go, Lang::Java] {
        assert!(!lx_state_stays_normal(lang, chr_blk));
        assert!(lx_state_stays_normal(lang, b"x = 1 // ok /*"));
        assert!(lx_state_stays_normal(lang, b"// col 0 /*"));
    }
    assert!(!lx_state_stays_normal(Lang::Rust, rust_raw));
    assert!(!lx_state_stays_normal(Lang::Go, go_raw));
    assert!(!lx_state_stays_normal(Lang::Java, java_txt));
    assert!(lx_state_stays_normal(Lang::Blood, chr_blk));

    // scan_state_only matches lex_line on every counterexample.
    let _ = lex_multiline_check(Lang::C, &["#include <dir//hdr.h> /*", "int x = 1;"]);
    let _ = lex_multiline_check(Lang::Cpp, &["#include <dir//hdr.h> /*", "int x = 1;"]);
    let _ = lex_multiline_check(Lang::C, &["#include <dir//hdr.h> \"a\\", "int x = 1;"]);
    let _ = lex_multiline_check(Lang::Cpp, &["#include <dir//hdr.h> \"a\\", "int x = 1;"]);
    for lang in [Lang::C, Lang::Cpp, Lang::Rust, Lang::Go, Lang::Java] {
        let _ = lex_multiline_check(lang, &["'\\//' /*", "let x = 1;"]);
    }
    let _ = lex_multiline_check(Lang::Rust, &["'\\//' r#\"", "let x = 1;"]);
    let _ = lex_multiline_check(Lang::Go, &["'\\//' `", "let x = 1;"]);
    let _ = lex_multiline_check(Lang::Java, &["'\\//' \"\"\"", "int x = 1;"]);

    // Overflow-free scan_quoted and kw_tag_2/3/4 guards at std.u64.MAX.
    let mut spans: Vec<TokenSpan> = vec![];
    let (end_q, esc_q) = scan_quoted(
        b"\"abc\"",
        usize::MAX,
        b'"',
        &mut spans,
        QuoteStyle::Escaped,
    );
    assert!(end_q == 5 && !esc_q);
    let (end_e, esc_e) = scan_quoted(b"", usize::MAX, b'"', &mut Discard, QuoteStyle::Escaped);
    assert!(end_e == 0 && !esc_e);
    for off in [usize::MAX, usize::MAX - 1, usize::MAX - 2, usize::MAX - 3] {
        assert!(kw_tag::<2>(b"if", off, b"ifK") == 0);
        assert!(kw_tag::<3>(b"let", off, b"letK") == 0);
        assert!(kw_tag::<4>(b"else", off, b"elseK") == 0);
        assert!(kw_tag::<2>(b"", off, b"ifK") == 0);
        assert!(kw_tag::<3>(b"", off, b"letK") == 0);
        assert!(kw_tag::<4>(b"", off, b"elseK") == 0);
    }

    // YAML lex_dispatch tiles trailing vertical whitespace through n with a Plain span.
    let y_samples: Vec<&[u8]> = vec![b"&a |\x0b", b"--- |\x0b", b"!t |\x0b", b"&a >\x0c"];
    for line in y_samples {
        let mut ys: Vec<TokenSpan> = vec![];
        let mut yst: LexState = lex_state_normal();
        lex_dispatch(Lang::Yaml, line, &mut yst, &mut ys);
        assert!(!ys.is_empty());
        assert!(ys[ys.len() - 1].end as usize == line.len());
        assert!(ys[ys.len() - 1].kind == TokenKind::Plain);
    }
}
