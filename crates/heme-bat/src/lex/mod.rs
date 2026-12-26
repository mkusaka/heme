//! Dispatch from a language to its line lexer.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
pub use crate::detect::{LangLookup, lookup_lang};
pub use crate::lut::*;
pub use crate::types::*;

mod cfamily;
mod config;
mod html;
mod js;
mod make;
mod markdown;
mod python;
mod shell;
mod sql;
mod web;

pub use cfamily::*;
pub use config::*;
pub use html::*;
pub use js::*;
pub use make::*;
pub use markdown::*;
pub use python::*;
pub use shell::*;
pub use sql::*;
pub use web::*;

// Every lexer covers `0..line.len()` exactly once, so the renderer never meets a gap.

#[inline(always)]
pub fn lx_gap<T: Tokens>(spans: &mut T, at: usize) {
    push_span(spans, at, TokenKind::Plain);
}

#[inline]
pub fn lx_trim_end(line: &[u8], from: usize, to: usize) -> usize {
    let mut e: usize = to;
    while e > from && is_space(line[e - 1]) {
        e -= 1;
    }
    e
}

#[inline]
pub fn lx_scan_digits(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n && is_digit(line[i]) {
        i += 1;
    }
    i
}

/// End of a quoted run starting at `at` (index just past the closing delimiter), or `line.len()`.
pub fn lx_find_quote_end(line: &[u8], at: usize, q: u8) -> usize {
    let n: usize = line.len();
    let mut i: usize = at + 1;
    while i < n {
        let hit: usize = find_byte(line, i, n, q);
        if hit >= n {
            return n;
        }
        if q == b'\'' {
            if hit + 1 < n && line[hit + 1] == b'\'' {
                i = hit + 2;
            } else {
                return hit + 1;
            }
        } else {
            let mut bs: usize = 0;
            let mut j: usize = hit;
            while j > at && line[j - 1] == b'\\' {
                bs += 1;
                j -= 1;
            }
            if (bs & 1) == 0 {
                return hit + 1;
            }
            i = hit + 1;
        }
    }
    n
}

/// Index of `a` followed by `b`, or `line.len()`.
pub fn lx_find_pair(line: &[u8], from: usize, a: u8, b: u8) -> usize {
    let n: usize = line.len();
    let mut i: usize = from;
    while i + 1 < n {
        let hit: usize = find_byte(line, i, n, a);
        if hit + 1 >= n {
            return n;
        }
        if line[hit + 1] == b {
            return hit;
        }
        i = hit + 1;
    }
    n
}

/// Start of the closing triple. TOML permits one or two literal quotes immediately
/// before it. Only a basic string consumes backslash escapes.
pub fn lx_find_triple(line: &[u8], from: usize, q: u8) -> usize {
    let n = line.len();
    let mut i = from;
    while i + 2 < n {
        let hit = if q == b'"' {
            find_byte2(line, i, n, q, b'\\')
        } else {
            find_byte(line, i, n, q)
        };
        if hit + 2 >= n {
            return n;
        }
        if line[hit] == b'\\' {
            i = hit + 2;
        } else if line[hit + 1] == q && line[hit + 2] == q {
            let mut end = hit + 3;
            while end < n && end < hit + 5 && line[end] == q {
                end += 1
            }
            return end - 3;
        } else {
            i = hit + 1;
        }
    }
    n
}

// plain text

pub fn lex_plaintext_line<T: Tokens>(line: &[u8], spans: &mut T) {
    if !line.is_empty() {
        push_span(spans, line.len(), TokenKind::Plain);
    }
}

// fenced-code language detection

pub fn detect_fence_lang(line: &[u8], from: usize) -> Lang {
    let n: usize = line.len();
    let mut i: usize = from;
    while i < n && is_space(line[i]) {
        i += 1;
    }
    if i < n && line[i] == b'{' {
        i += 1;
    }
    if i < n && line[i] == b'.' {
        i += 1;
    }
    let start: usize = i;
    while i < n && (is_ident_cont(line[i]) || line[i] == b'+' || line[i] == b'#') {
        i += 1;
    }
    lookup_lang(&line[start..i], LangLookup::Fence).unwrap_or(Lang::Plaintext)
}

// dispatch

/// Both passes must choose the same dialect. A skipped line updates exactly the state
/// that highlighting would carry to the next line, without writing any spans.
#[inline(always)]
pub fn lex_dispatch<T: Tokens>(lang: Lang, line: &[u8], state: &mut LexState, spans: &mut T) {
    match lang {
        Lang::Plaintext => {
            if T::LIVE {
                lex_plaintext_line(line, spans)
            }
        }
        Lang::Rust => lex_cfamily_line(Lang::Rust, line, state, spans),
        Lang::Blood => lex_cfamily_line(Lang::Blood, line, state, spans),
        Lang::Go => lex_cfamily_line(Lang::Go, line, state, spans),
        Lang::C => lex_cfamily_line(Lang::C, line, state, spans),
        Lang::Cpp => lex_cfamily_line(Lang::Cpp, line, state, spans),
        Lang::Zig => lex_cfamily_line(Lang::Zig, line, state, spans),
        Lang::Java => lex_cfamily_line(Lang::Java, line, state, spans),
        Lang::TypeScript => webjs_core(line, state, spans, JsDialect::Ts),
        Lang::JavaScript => webjs_core(line, state, spans, JsDialect::Js),
        Lang::Html => webmk_core(line, state, spans, Lang::Html),
        Lang::Xml => webmk_core(line, state, spans, Lang::Xml),
        Lang::Css => webcss_core(line, state, spans),
        Lang::Json => {
            if T::LIVE {
                lex_json_line(line, spans)
            }
        }
        Lang::Dockerfile => {
            if T::LIVE {
                lex_dockerfile_line(line, spans)
            }
        }
        Lang::Diff => {
            if T::LIVE {
                lex_diff_line(line, spans)
            }
        }
        Lang::Ini => {
            if T::LIVE {
                lex_ini_line(line, spans)
            }
        }
        Lang::Markdown => {
            if T::LIVE {
                lex_markdown_line(line, state, spans)
            } else {
                let _ = markdown_fence(line, state, spans);
            }
        }
        Lang::Python => lex_python_line(line, state, spans),
        Lang::Shell => lex_shell_line(line, state, spans),
        Lang::Sql => lex_sql_line(line, state, spans),
        Lang::Makefile => lex_makefile_line(line, state, spans),
        Lang::Yaml => lex_yaml_line(line, state, spans),
        Lang::Toml => lex_toml_line(line, state, spans),
    }
}

/// Span ends tile a nonempty line through line.len(). For lines too large for compact
/// offsets, advance state and let the renderer paint the whole line as plain text.
pub fn lex_line<T: Tokens>(lang: Lang, line: &[u8], state: &mut LexState, spans: &mut T) {
    if line.len() > u32::MAX as usize {
        scan_state_only(lang, line, state);
        return;
    }
    lex_dispatch(lang, line, state, spans);
    push_span(spans, line.len(), TokenKind::Plain);
}

/// Whether `line` provably leaves the carried `LexState` untouched while it is normal (no
/// multi-line construct open). Each arm names the only bytes that can open one in that language,
/// so a hit skips the scan but never a construct: the state after such a line is byte-identical
/// to the one before it, which is exactly what a full scan would leave behind too.
pub fn lx_state_stays_normal(lang: Lang, line: &[u8]) -> bool {
    let n: usize = line.len();
    match lang {
        // Even a bare identifier changes the interpretation of a slash on the next line.
        Lang::TypeScript | Lang::JavaScript => false,
        // Comments and CDATA start at `<`; an entity reference (`&`) only ever changes spans.
        Lang::Html | Lang::Xml => find_byte(line, 0, n, b'<') >= n,
        // Block comment (`/`) or the brace that enters a declaration block.
        Lang::Css => find_byte2(line, 0, n, b'/', b'{') >= n,
        // A triple-quoted string is the only multi-line form Python and TOML know.
        Lang::Python | Lang::Toml => find_byte2(line, 0, n, b'"', b'\'') >= n,
        // A fence needs backticks or tildes as the line's first non-space bytes.
        Lang::Markdown => {
            let ind = markdown_fence_start(line);
            if ind >= n {
                true
            } else {
                line[ind] != b'`' && line[ind] != b'~'
            }
        }
        // Blood has no block comments; only raw strings (`r#*"`) can cross lines.
        Lang::Blood => {
            let mut i: usize = 0;
            while i < n {
                let hit: usize = find_byte(line, i, n, b'"');
                if hit >= n {
                    break;
                }
                let mut k: usize = hit;
                while k > 0 && line[k - 1] == b'#' {
                    k -= 1
                }
                if k > 0 && line[k - 1] == b'r' {
                    return false;
                }
                i = hit + 1;
            }
            true
        }
        // C-family block comments, multiline strings and Go raw strings; a `//` before any
        // opener (and not after `'`, or `#`/`<` in C/C++) comments out the rest of the line.
        Lang::Go => {
            let hit: usize = find_byte3(line, 0, n, b'/', b'"', b'`');
            hit >= n
                || (line[hit] == b'/'
                    && hit + 1 < n
                    && line[hit + 1] == b'/'
                    && find_byte(line, 0, hit, b'\'') >= hit)
        }
        Lang::Rust | Lang::Java => {
            let hit: usize = find_byte2(line, 0, n, b'/', b'"');
            hit >= n
                || (line[hit] == b'/'
                    && hit + 1 < n
                    && line[hit + 1] == b'/'
                    && find_byte(line, 0, hit, b'\'') >= hit)
        }
        Lang::C | Lang::Cpp => {
            let hit: usize = find_byte2(line, 0, n, b'/', b'"');
            hit >= n
                || (line[hit] == b'/'
                    && hit + 1 < n
                    && line[hit + 1] == b'/'
                    && find_byte3(line, 0, hit, b'\'', b'#', b'<') >= hit)
        }
        Lang::Plaintext | Lang::Json | Lang::Dockerfile | Lang::Diff | Lang::Ini | Lang::Zig => {
            true
        }
        Lang::Shell | Lang::Sql | Lang::Yaml | Lang::Makefile => false,
    }
}

/// Advance `state` across one line without emitting spans. Every language routes to its own
/// scanner — never a shared guess — so a line skipped by `-r` resumes exactly where a highlighted
/// run would have left the state. With nothing open, a line holding none of its language's
/// multi-line openers is skipped outright (`lx_state_stays_normal`).
pub fn scan_state_only(lang: Lang, line: &[u8], state: &mut LexState) {
    if (matches!(state.mode, LexMode::Normal))
        && state.fence.is_none()
        && lx_state_stays_normal(lang, line)
    {
        return;
    }
    lex_dispatch(lang, line, state, &mut Discard)
}
