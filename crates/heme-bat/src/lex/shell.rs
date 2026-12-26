//! POSIX shell and Bash.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
use super::*;

// Shell / Bash

#[inline]
pub fn sh_word_break(b: u8) -> bool {
    is_space(b)
        || b == b';'
        || b == b'&'
        || b == b'|'
        || b == b'<'
        || b == b'>'
        || b == b'('
        || b == b')'
        || b == b'`'
}

#[inline]
pub fn script_delimiter_len(n: usize) -> u8 {
    n.min(u8::MAX.into()) as u8
}

/// Parse a heredoc opener starting at the first `<` of `<<`, recording the delimiter hash,
/// its length and the tab-strip flag in `state`. Returns the index after the word.
pub fn sh_heredoc_open(line: &[u8], at: usize, state: &mut LexState) -> usize {
    let n: usize = line.len();
    let p = at + 2;
    let strip = p < n && line[p] == b'-';
    let start = scan_hspace(line, if strip { p + 1 } else { p });
    if start == n || sh_word_break(line[start]) || line[start] == b'#' {
        return start;
    }

    // Hash the quote-removed word as we go. Quoted and unquoted parts concatenate;
    // inside double quotes only shell-special bytes lose their backslash.
    let mut i = start;
    let mut q: u8 = 0;
    let mut len: usize = 0;
    let mut hash = FNV_OFFSET_32;
    while i < n {
        let mut b = line[i];
        if q == 0 && sh_word_break(b) {
            break;
        }
        i += 1;
        if q == 0 && (b == b'\'' || b == b'"') {
            q = b;
            continue;
        }
        if q != 0 && b == q {
            q = 0;
            continue;
        }
        if b == b'\\' && q != b'\'' {
            if i == n {
                return n;
            }
            let next = line[i];
            if q == 0 || next == b'$' || next == b'"' || next == b'\\' || next == b'`' {
                b = next;
                i += 1;
            }
        }
        hash = fnv1a_byte(hash, b);
        len += 1;
    }
    if q != 0 {
        return i;
    }
    state.depth = 1;
    state.delim = if strip { 1 } else { 0 };
    state.heredoc_len = script_delimiter_len(len);
    state.extra = hash;
    i
}

/// True when `line[start..]` is the active heredoc delimiter.
pub fn sh_heredoc_matches(line: &[u8], start: usize, st: LexState) -> bool {
    let n: usize = line.len();
    if script_delimiter_len(n - start) != st.heredoc_len {
        return false;
    }
    fnv1a_32(line, start, n) == st.extra
}

/// A literal `$` ends before the next byte so the caller still sees quotes and escapes.
pub fn sh_var_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let i: usize = at + 1;
    if i >= n {
        return n;
    }
    let b: u8 = line[i];
    if b == b'{' {
        let close: usize = find_byte(line, i + 1, n, b'}');
        if close >= n {
            return n;
        }
        return close + 1;
    }
    if is_ident_start(b) {
        return scan_ident(line, i);
    }
    if is_digit(b)
        || b == b'?'
        || b == b'$'
        || b == b'!'
        || b == b'#'
        || b == b'*'
        || b == b'@'
        || b == b'-'
    {
        return i + 1;
    }
    i
}

/// Ordinary single quotes are literal. ANSI-C quotes allow escapes but no expansions;
/// locale quotes have the same rules as ordinary double quotes.
pub fn sh_quote_scan<T: Tokens>(
    line: &[u8],
    from: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n = line.len();
    let double = state.mode == LexMode::ShellDouble;
    let single = state.mode == LexMode::ShellSingle;
    let delim: u8 = if double { b'"' } else { b'\'' };
    let mut i = from;
    while i < n {
        let hit: usize = if single {
            find_byte(line, i, n, delim)
        } else if double {
            find_byte3(line, i, n, delim, b'\\', b'$')
        } else {
            find_byte2(line, i, n, delim, b'\\')
        };
        if hit >= n {
            break;
        }
        let b = line[hit];
        if b == delim {
            push_span(spans, hit + 1, TokenKind::StringLit);
            state.mode = LexMode::Normal;
            return hit + 1;
        }
        if b == b'\\' {
            push_span(spans, hit, TokenKind::StringLit);
            i = if hit + 1 < n { hit + 2 } else { n };
            push_span(spans, i, TokenKind::Escape);
        } else {
            if hit + 1 < n && line[hit + 1] == b'(' {
                push_span(spans, hit, TokenKind::StringLit);
                return hit;
            }
            let end = sh_var_end(line, hit);
            if end > hit + 1 {
                push_span(spans, hit, TokenKind::StringLit);
                push_span(spans, end, TokenKind::Variable);
            }
            i = end;
        }
    }
    push_span(spans, n, TokenKind::StringLit);
    n
}

/// Classify a shell word by length bucket.
/// Classify a shell word into `'K'` (Keyword), `'C'` (Control), `'O'` (Control that opens a
/// command position for the next word), or `0` (Plain).
pub fn sh_ident_tag(line: &[u8], from: usize, to: usize) -> u8 {
    match to - from {
        2 => kw_tag::<2>(line, from, b"doOfiCifOinC"),
        3 => kw_tag::<3>(line, from, b"forCsetK"),
        4 => kw_tag::<4>(
            line,
            from,
            b"caseCdoneCechoKelifOelseOesacCevalKexecKexitCtestKthenOtimeOtrapKtrueK",
        ),
        5 => kw_tag::<5>(line, from, b"breakCfalseKlocalKshiftCunsetKuntilOwhileO"),
        6 => kw_tag::<6>(line, from, b"coprocOexportKprintfKreturnCselectCsourceK"),
        7 => kw_tag::<7>(line, from, b"declareKtypesetK"),
        8 => kw_tag::<8>(line, from, b"continueCfunctionCreadonlyK"),
        _ => 0u8,
    }
}

/// Byte length of a shell operator starting at `at`, or 0 for a single byte.
pub fn sh_operator_len(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    if at + 2 <= n {
        let a: u8 = line[at];
        let b: u8 = line[at + 1];
        if a == b'&' && (b == b'&' || b == b'>') {
            return 2;
        }
        if a == b'|' && (b == b'|' || b == b'&') {
            return 2;
        }
        if a == b'>' && (b == b'>' || b == b'&' || b == b'|') {
            return 2;
        }
        if a == b'<' && (b == b'<' || b == b'&') {
            return 2;
        }
        if a == b';' && (b == b';' || b == b'&') {
            return 2;
        }
        if (a == b'=' || a == b'!') && b == b'=' {
            return 2;
        }
        if (a == b'[' && b == b'[') || (a == b']' && b == b']') {
            return 2;
        }
    }
    0
}

/// A bare '((' can also start two subshells. Adjacent command words or a
/// quoted heredoc are evidence of shell syntax before the first ')' arrives.
pub fn sh_arithmetic_pair(line: &[u8], from: usize) -> bool {
    let first = scan_hspace(line, from);
    if first >= line.len() || !is_ident_start(line[first]) {
        return true;
    }
    let end = scan_ident(line, first);
    let next = scan_hspace(line, end);
    if next >= line.len() {
        return true;
    }
    if next > end && is_ident_cont(line[next]) {
        return false;
    }
    if slice_starts_with(line, next, "<<") {
        let start = if slice_starts_with(line, next, "<<-") {
            next + 3
        } else {
            next + 2
        };
        let word = scan_hspace(line, start);
        if word < line.len() && (line[word] == b'\'' || line[word] == b'"' || line[word] == b'\\') {
            return false;
        }
    }
    true
}

/// Lex one shell source line, carrying multi-line quotes and heredoc state.
pub fn lex_shell_line<T: Tokens>(line: &[u8], state: &mut LexState, spans: &mut T) {
    let n: usize = line.len();
    if state.mode == LexMode::Normal && state.depth == 1 {
        state.depth = 0;
        state.mode = LexMode::Heredoc;
    }
    if state.mode == LexMode::Heredoc {
        let start: usize = if (state.delim & 1) != 0 {
            script_skip_tabs(line, 0)
        } else {
            0
        };
        if sh_heredoc_matches(line, start, *state) {
            if start > 0 {
                push_span(spans, start, TokenKind::Plain);
            }
            push_span(spans, n, TokenKind::Tag);
            state.mode = LexMode::Normal;
            state.delim = 0;
            state.heredoc_len = 0;
            state.extra = 0;
        } else {
            push_span(spans, n, TokenKind::StringLit);
        }
        return;
    }
    let mut i: usize = 0;
    let mut cmd: bool = true;
    if matches!(
        state.mode,
        LexMode::ShellDouble | LexMode::ShellSingle | LexMode::ShellAnsi
    ) {
        i = sh_quote_scan(line, 0, state, spans);
        cmd = false;
    }
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            let e: usize = scan_hspace(line, i);
            push_span(spans, e, TokenKind::Plain);
            i = e;
            continue;
        }
        if b == b'#' {
            if i == 0
                || is_space(line[i - 1])
                || line[i - 1] == b';'
                || line[i - 1] == b'&'
                || line[i - 1] == b'|'
                || line[i - 1] == b'('
            {
                let shebang = i == 0 && n > 1 && line[1] == b'!';
                push_span(
                    spans,
                    n,
                    if shebang {
                        TokenKind::Attribute
                    } else {
                        TokenKind::Comment
                    },
                );
                return;
            }
            push_span(spans, i + 1, TokenKind::Plain);
            i += 1;
            continue;
        }
        let prefixed = b == b'$' && i + 1 < n && (line[i + 1] == b'"' || line[i + 1] == b'\'');
        if b == b'"' || b == b'\'' || prefixed {
            if prefixed {
                i += 1
            }
            state.mode = if line[i] == b'"' {
                LexMode::ShellDouble
            } else if prefixed {
                LexMode::ShellAnsi
            } else {
                LexMode::ShellSingle
            };
            i = sh_quote_scan(line, i + 1, state, spans);
            cmd = false;
            continue;
        }
        if b == b'`' {
            i = lex_quoted_string(line, i, b'`', spans);
            cmd = false;
            continue;
        }
        if b == b'\\' {
            i = if i + 1 < n { i + 2 } else { n };
            push_span(spans, i, TokenKind::Escape);
            continue;
        }
        // Lex substitutions as shell code, not an opaque variable. Each '(' gets
        // a frame: the inner one of a bare '((' may be arithmetic, but its single
        // ')' also ends that interpretation in '((cmd) || cat <<EOF ...)'.
        let substitution = b == b'$' && i + 1 < n && line[i + 1] == b'(';
        if substitution || b == b'(' {
            let paren = if substitution { i + 1 } else { i };
            let pair = paren + 1 < n && line[paren + 1] == b'(';
            let outer_math = !substitution && (state.shell_math & 1) != 0;
            state.shell_math <<= 1;
            state.shell_quoted <<= 1;
            if outer_math {
                state.shell_math |= 1
            }
            if state.mode == LexMode::ShellDouble {
                state.shell_quoted |= 1;
                state.mode = LexMode::Normal;
            }
            i = paren + 1;
            if pair {
                state.shell_math <<= 1;
                state.shell_quoted <<= 1;
                i += 1;
                if substitution || outer_math || sh_arithmetic_pair(line, i) {
                    state.shell_math |= 1
                }
            }
            push_span(spans, i, TokenKind::Punctuation);
            cmd = (state.shell_math & 1) == 0;
            continue;
        }
        if b == b')' {
            let resume_double = (state.shell_quoted & 1) != 0;
            state.shell_math >>= 1;
            state.shell_quoted >>= 1;
            i += 1;
            push_span(spans, i, TokenKind::Punctuation);
            if resume_double {
                state.mode = LexMode::ShellDouble;
                i = sh_quote_scan(line, i, state, spans);
            }
            cmd = false;
            continue;
        }
        if b == b'$' {
            let e: usize = sh_var_end(line, i);
            push_span(
                spans,
                e,
                if e > i + 1 {
                    TokenKind::Variable
                } else {
                    TokenKind::Plain
                },
            );
            i = e;
            cmd = false;
            continue;
        }
        if (state.shell_math & 1) == 0
            && b == b'<'
            && i + 1 < n
            && line[i + 1] == b'<'
            && (i + 2 >= n || line[i + 2] != b'<')
        {
            let e: usize = sh_heredoc_open(line, i, state);
            push_span(spans, e, TokenKind::Operator);
            i = e;
            cmd = false;
            continue;
        }
        if is_ident_start(b) {
            let e: usize = scan_ident(line, i);
            let tag: u8 = sh_ident_tag(line, i, e);
            if tag != 0u8 {
                push_span(
                    spans,
                    e,
                    if tag == b'K' {
                        TokenKind::Keyword
                    } else {
                        TokenKind::Control
                    },
                );
                cmd = tag == b'O';
                i = e;
                continue;
            }
            if e < n
                && line[e] == b'='
                && (e + 1 >= n || (line[e + 1] != b'=' && line[e + 1] != b'~'))
            {
                push_span(spans, e, TokenKind::Variable);
                push_span(spans, e + 1, TokenKind::Operator);
                i = e + 1;
                cmd = false;
                continue;
            }
            push_span(
                spans,
                e,
                if cmd {
                    TokenKind::Function
                } else {
                    TokenKind::Plain
                },
            );
            i = e;
            cmd = false;
            continue;
        }
        if is_digit(b) {
            let e: usize = scan_number(line, i);
            push_span(spans, e, TokenKind::Number);
            i = e;
            cmd = false;
            continue;
        }
        if b >= 0x80 {
            push_span(spans, i + 1, TokenKind::Plain);
            i += 1;
            continue;
        }
        let oplen: usize = sh_operator_len(line, i);
        if oplen > 1 {
            push_span(spans, i + oplen, TokenKind::Operator);
            if b == b';' || b == b'|' || b == b'&' {
                cmd = true;
            }
            i += oplen;
            continue;
        }
        if b == b'{' || b == b'}' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            if b == b'{' {
                cmd = true
            }
            i += 1;
            continue;
        }
        if b == b';' || b == b'|' || b == b'&' {
            push_span(spans, i + 1, TokenKind::Operator);
            cmd = true;
            i += 1;
            continue;
        }
        push_span(spans, i + 1, TokenKind::Operator);
        i += 1;
    }
    push_span(spans, n, TokenKind::Plain);
}
