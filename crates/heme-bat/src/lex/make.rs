//! Makefile, and the helpers shared by the script lexers.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
use super::*;

// Compiled, allocation-free lexers for the scripting, query and build languages:
// Python, shell, SQL and Makefile. Each lexer tracks multi-line state in a
// `LexState` so a caller can stream a file one line at a time.

// Shared helpers

/// Length of a run of leading tabs (used to strip tabs from `<<-` heredoc bodies).
pub fn script_skip_tabs(line: &[u8], from: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = from;
    while i < n && line[i] == b'\t' {
        i += 1;
    }
    i
}

/// `true` when `line` ends with an odd run of backslashes (the final one escapes the newline).
#[inline]
pub fn script_trailing_escape(line: &[u8]) -> bool {
    let n: usize = line.len();
    let mut i: usize = n;
    while i > 0 && line[i - 1] == b'\\' {
        i -= 1;
    }
    (n - i) % 2 == 1
}

// Makefile

/// End of a make variable reference (`$(...)`, `${...}`, `$@`, `$<`) starting at `$`.
pub fn mk_var_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let i: usize = at + 1;
    if i >= n {
        return n;
    }
    let b: u8 = line[i];
    if b == b'(' || b == b'{' {
        let close: u8 = if b == b'(' { b')' } else { b'}' };
        let mut depth: usize = 1;
        let mut j: usize = i + 1;
        while j < n && depth > 0 {
            let c: u8 = line[j];
            if c == b {
                depth += 1;
            } else if c == close {
                depth -= 1;
            }
            j += 1;
        }
        return j;
    }
    i + 1
}

/// End of a make word (directive, variable name, target or path).
pub fn mk_word_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let b: u8 = line[i];
        if is_ident_cont(b) || b == b'.' || b == b'-' || b == b'%' || b == b'/' || b == b'*' {
            i += 1;
        } else {
            break;
        }
    }
    i
}

/// End of a make name, which may itself be a `$(VAR)` reference.
pub fn mk_name_end(line: &[u8], at: usize) -> usize {
    if at < line.len() && line[at] == b'$' {
        let e: usize = mk_var_end(line, at);
        return mk_word_end(line, e);
    }
    mk_word_end(line, at)
}

/// Only an odd run of backslashes immediately before the newline escapes it.
pub fn mk_tail_mode(line: &[u8], continuation: LexMode) -> LexMode {
    if script_trailing_escape(line) {
        continuation
    } else {
        LexMode::Normal
    }
}

/// Decide the next mode before the highlight pass splits directives, assignments and rules.
pub fn mk_head_mode(line: &[u8], start: usize, end: usize) -> LexMode {
    if slice_eq_str(line, start, end, "define") {
        LexMode::MakeDefine
    } else {
        mk_tail_mode(line, LexMode::MakeContinuation)
    }
}

/// Index of the rule colon at or after `from`, or `line.len()` when this is an assignment
/// or a line without a rule separator.
pub fn mk_find_colon(line: &[u8], from: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = from;
    while i < n {
        let b: u8 = line[i];
        if b == b'$' {
            i = mk_var_end(line, i);
            continue;
        }
        if b == b'"' || b == b'\'' {
            let close: usize = find_byte(line, i + 1, n, b);
            if close >= n {
                return n;
            }
            i = close + 1;
            continue;
        }
        if b == b':' {
            if i + 1 < n && line[i + 1] == b'=' {
                return n;
            }
            return i;
        }
        if b == b'=' || b == b'#' {
            return n;
        }
        i += 1;
    }
    n
}

/// End of an assignment operator (`=`, `:=`, `::=`, `?=`, `+=`, `!=`), or 0.
pub fn mk_assign_op_end(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    if at >= n {
        return 0;
    }
    let b: u8 = line[at];
    if b == b'=' {
        if at + 1 < n && line[at + 1] == b'=' {
            return 0;
        }
        return at + 1;
    }
    if b == b'?' || b == b'+' || b == b'!' {
        if at + 1 < n && line[at + 1] == b'=' {
            return at + 2;
        }
        return 0;
    }
    if b == b':' {
        if at + 1 < n && line[at + 1] == b'=' {
            return at + 2;
        }
        if at + 2 < n && line[at + 1] == b':' && line[at + 2] == b'=' {
            return at + 3;
        }
        return 0;
    }
    0
}

/// Classify a make directive, conditional or special target.
pub fn mk_directive_kind(line: &[u8], from: usize, to: usize) -> TokenKind {
    if from >= to {
        return TokenKind::Plain;
    }
    let tag: u8 = match to - from {
        4 => kw_tag::<4>(line, from, b"elseCifeqC"),
        5 => kw_tag::<5>(line, from, b"endefKendifCifdefCifneqCvpathK"),
        6 => kw_tag::<6>(line, from, b".PHONYK.POSIXKdefineKexportKifndefC"),
        7 => kw_tag::<7>(line, from, b".IGNOREK.SILENTKincludeK"),
        8 => kw_tag::<8>(
            line,
            from,
            b"-includeK.DEFAULTKoverrideKsincludeKundefineKunexportK",
        ),
        9 => kw_tag::<9>(line, from, b".ONESHELLK.PRECIOUSK.SUFFIXESK"),
        10 => {
            if slice_eq_b(line, from, to, b".SECONDARY") {
                b'K'
            } else {
                0u8
            }
        }
        12 => {
            if slice_eq_b(line, from, to, b".NOTPARALLEL") {
                b'K'
            } else {
                0u8
            }
        }
        13 => {
            if slice_eq_b(line, from, to, b".INTERMEDIATE") {
                b'K'
            } else {
                0u8
            }
        }
        16 => kw_tag::<16>(line, from, b".DELETE_ON_ERRORK.SECONDEXPANSIONK"),
        21 if slice_eq_b(line, from, to, b".EXPORT_ALL_VARIABLES") => b'K',
        _ => 0u8,
    };
    kw_tag_kind(tag)
}

/// Shared Makefile scanner (`mode`: 0 = tail, 1 = targets, 2 = recipe).
pub fn mk_scan_range<T: Tokens>(line: &[u8], from: usize, to: usize, mode: u8, spans: &mut T) {
    let mut i: usize = from;
    let mut cmd: bool = mode != 0u8;
    while i < to {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            let e: usize = scan_hspace(line, i);
            push_span(spans, e, TokenKind::Plain);
            i = e;
            continue;
        }
        if mode != 1u8 && b == b'#' {
            push_span(spans, to, TokenKind::Comment);
            return;
        }
        if b == b'$' {
            let e: usize = mk_var_end(line, i);
            push_span(spans, e, TokenKind::Variable);
            i = e;
            if mode == 2u8 {
                cmd = false
            }
            continue;
        }
        if mode != 1u8 && (b == b'"' || b == b'\'') {
            i = lex_quoted_string(line, i, b, spans);
            if mode == 2u8 {
                cmd = false
            }
            continue;
        }
        if mode == 2u8 && cmd && (b == b'@' || b == b'-' || b == b'+') {
            push_span(spans, i + 1, TokenKind::Operator);
            i += 1;
            continue;
        }
        if mode == 0u8 && is_digit(b) {
            let e: usize = scan_number(line, i);
            push_span(spans, e, TokenKind::Number);
            i = e;
            continue;
        }
        if mode == 0u8 && is_ident_cont(b) {
            let e: usize = scan_ident(line, i);
            push_span(spans, e, TokenKind::Plain);
            i = e;
            continue;
        }
        if mode != 0u8
            && (is_ident_cont(b)
                || b == b'.'
                || b == b'-'
                || b == b'/'
                || (mode == 1u8 && (b == b'%' || b == b'*'))
                || (mode == 2u8 && (b == b'=' || b == b':')))
        {
            let e: usize = mk_word_end(line, i);
            if e == i {
                push_span(spans, i + 1, TokenKind::Plain);
                i += 1;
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
            if mode == 2u8 {
                cmd = false
            }
            continue;
        }
        if mode != 1u8
            && (b == b'('
                || b == b')'
                || b == b','
                || b == b';'
                || b == b'|'
                || b == b'&'
                || b == b'<'
                || b == b'>'
                || (mode == 0u8 && (b == b'=' || b == b':' || b == b'\\' || b == b'%')))
        {
            push_span(spans, i + 1, TokenKind::Operator);
            i += 1;
            continue;
        }
        push_span(spans, i + 1, TokenKind::Plain);
        i += 1;
    }
}

/// Lex the value half of a make assignment, prerequisite list or directive argument.
pub fn mk_scan_tail<T: Tokens>(line: &[u8], from: usize, spans: &mut T) -> usize {
    let n: usize = line.len();
    mk_scan_range(line, from, n, 0u8, spans);
    n
}

/// Lex the names of a make rule target list.
pub fn mk_targets<T: Tokens>(line: &[u8], from: usize, to: usize, spans: &mut T) {
    mk_scan_range(line, from, to, 1u8, spans);
}

/// Lex one recipe line (starting after the leading tab), highlighting `$(VAR)` and the command.
pub fn mk_recipe<T: Tokens>(line: &[u8], from: usize, spans: &mut T) {
    mk_scan_range(line, from, line.len(), 2u8, spans);
}
/// Lex the body of a `define` block, highlighting nested `$(VAR)` references.
pub fn mk_define_body<T: Tokens>(line: &[u8], from: usize, spans: &mut T) {
    let n: usize = line.len();
    let mut i: usize = from;
    let mut run: usize = from;
    while i < n {
        if line[i] == b'$' {
            let e: usize = mk_var_end(line, i);
            if i > run {
                push_span(spans, i, TokenKind::StringLit);
            }
            push_span(spans, e, TokenKind::Variable);
            i = e;
            run = e;
            continue;
        }
        i += 1;
    }
    push_span(spans, n, TokenKind::StringLit);
}

/// Try to lex `NAME op` at `from`, returning the index after the operator (or 0).
pub fn mk_assignment_at<T: Tokens>(line: &[u8], from: usize, spans: &mut T) -> usize {
    let p: usize = scan_hspace(line, from);
    let ne: usize = mk_name_end(line, p);
    if ne == p {
        return 0;
    }
    let q: usize = scan_hspace(line, ne);
    let op_end: usize = mk_assign_op_end(line, q);
    if op_end == 0 {
        return 0;
    }
    if p > from {
        push_span(spans, p, TokenKind::Plain);
    }
    push_span(spans, ne, TokenKind::Variable);
    push_span(spans, op_end, TokenKind::Operator);
    op_end
}

/// Lex one Makefile line, carrying `define` block and continuation state.
pub fn lex_makefile_line<T: Tokens>(line: &[u8], state: &mut LexState, spans: &mut T) {
    let n: usize = line.len();
    if n == 0 {
        if matches!(
            state.mode,
            LexMode::MakeContinuation | LexMode::MakeRecipeContinuation
        ) {
            *state = lex_state_normal()
        }
        return;
    }
    if state.mode == LexMode::MakeDefine {
        let s: usize = scan_hspace(line, 0);
        let e: usize = scan_ident(line, s);
        let closing = slice_eq_str(line, s, e, "endef");
        if closing {
            *state = lex_state_normal()
        }
        if !T::LIVE {
            return;
        }
        if closing {
            push_span(spans, s, TokenKind::Plain);
            push_span(spans, e, TokenKind::Control);
            push_span(spans, n, TokenKind::Plain);
        } else {
            mk_define_body(line, 0, spans);
        }
        return;
    }
    if state.mode == LexMode::MakeContinuation {
        state.mode = mk_tail_mode(line, LexMode::MakeContinuation);
        if !T::LIVE {
            return;
        }
        mk_scan_tail(line, 0, spans);
        push_span(spans, n, TokenKind::Plain);
        return;
    }
    if line[0] == b'\t' || state.mode == LexMode::MakeRecipeContinuation {
        state.mode = mk_tail_mode(line, LexMode::MakeRecipeContinuation);
        if !T::LIVE {
            return;
        }
        let start: usize = if line[0] == b'\t' { 1 } else { 0 };
        push_span(spans, start, TokenKind::Plain);
        mk_recipe(line, start, spans);
        push_span(spans, n, TokenKind::Plain);
        return;
    }
    let s: usize = scan_hspace(line, 0);
    if s >= n || line[s] == b'#' {
        if !T::LIVE {
            return;
        }
        push_span(spans, s, TokenKind::Plain);
        push_span(spans, n, TokenKind::Comment);
        return;
    }
    let wend: usize = mk_name_end(line, s);
    state.mode = mk_head_mode(line, s, wend);
    if !T::LIVE {
        return;
    }
    push_span(spans, s, TokenKind::Plain);
    let kind: TokenKind = mk_directive_kind(line, s, wend);
    if kind != TokenKind::Plain {
        push_span(spans, wend, kind);
        if state.mode == LexMode::MakeDefine || slice_eq_str(line, s, wend, "undefine") {
            let p: usize = scan_hspace(line, wend);
            let ne: usize = mk_word_end(line, p);
            if ne > p {
                push_span(spans, ne, TokenKind::Variable);
            }
            mk_scan_tail(line, ne, spans);
            push_span(spans, n, TokenKind::Plain);
            return;
        }
        let aend: usize = mk_assignment_at(line, wend, spans);
        if aend > 0 {
            mk_scan_tail(line, aend, spans);
        } else {
            mk_scan_tail(line, wend, spans);
        }
        push_span(spans, n, TokenKind::Plain);
        return;
    }
    let aend: usize = mk_assignment_at(line, s, spans);
    if aend > 0 {
        mk_scan_tail(line, aend, spans);
        push_span(spans, n, TokenKind::Plain);
        return;
    }
    let cp: usize = mk_find_colon(line, s);
    if cp < n {
        mk_targets(line, s, cp, spans);
        let op_end: usize = if cp + 1 < n && line[cp + 1] == b':' {
            cp + 2
        } else {
            cp + 1
        };
        push_span(spans, op_end, TokenKind::Operator);
        mk_scan_tail(line, op_end, spans);
        push_span(spans, n, TokenKind::Plain);
        return;
    }
    mk_scan_tail(line, s, spans);
    push_span(spans, n, TokenKind::Plain);
}
