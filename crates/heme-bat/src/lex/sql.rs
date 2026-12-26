//! SQL.
//! Ported from the pinned Blood highlighter; spans must match it byte for byte.
use super::*;

// SQL

/// Index of the `*` byte of a closing block-comment delimiter at or after `from`, or
/// `line.len()` when the comment continues past this line.
pub fn sql_block_close(line: &[u8], from: usize) -> usize {
    let n: usize = line.len();
    let mut i: usize = from;
    while i + 1 < n {
        let hit: usize = find_byte(line, i, n, b'*');
        if hit + 1 >= n {
            return n;
        }
        if line[hit + 1] == b'/' {
            return hit;
        }
        i = hit + 1;
    }
    n
}

/// Parse a dollar-quote tag at `at` (a `$` byte). Returns (end, tag hash, tag length);
/// `end == at` means the bytes do not form a tag.
pub fn sql_tag_at(line: &[u8], at: usize) -> (usize, u32, u8) {
    let n: usize = line.len();
    let mut j: usize = at + 1;
    while j < n && is_ident_cont(line[j]) {
        j += 1;
    }
    if j >= n || line[j] != b'$' {
        return (at, 0u32, 0u8);
    }
    (
        j + 1,
        fnv1a_32(line, at + 1, j),
        script_delimiter_len(j - at - 1),
    )
}

/// Scan a single-quoted SQL string body from `at`. A doubled quote always escapes the delimiter;
/// inside `E'...'` (`escapes`), so does a backslash-protected byte, so `E'\''` closes at its last
/// quote instead of running on. `state.delim` carries the escape flag across a line break.
pub fn sql_squote_scan<T: Tokens>(
    line: &[u8],
    at: usize,
    escapes: bool,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = if escapes {
            find_byte2(line, i, n, b'\'', b'\\')
        } else {
            find_byte(line, i, n, b'\'')
        };
        if hit >= n {
            push_span(spans, n, TokenKind::StringLit);
            return n;
        }
        if line[hit] == b'\\' {
            push_span(spans, hit, TokenKind::StringLit);
            let esc_end: usize = if hit + 1 < n { hit + 2 } else { n };
            push_span(spans, esc_end, TokenKind::Escape);
            i = esc_end;
            continue;
        }
        if hit + 1 < n && line[hit + 1] == b'\'' {
            push_span(spans, hit + 2, TokenKind::StringLit);
            i = hit + 2;
            continue;
        }
        push_span(spans, hit + 1, TokenKind::StringLit);
        state.mode = LexMode::Normal;
        state.delim = 0;
        return hit + 1;
    }
    push_span(spans, n, TokenKind::StringLit);
    n
}

/// Scan a dollar-quoted SQL body from `at` looking for the matching `$tag$`.
pub fn sql_dollar_scan<T: Tokens>(
    line: &[u8],
    at: usize,
    state: &mut LexState,
    spans: &mut T,
) -> usize {
    let n: usize = line.len();
    let mut i: usize = at;
    while i < n {
        let hit: usize = find_byte(line, i, n, b'$');
        if hit >= n {
            push_span(spans, n, TokenKind::StringLit);
            return n;
        }
        let (tag_end, tag_hash, tag_len): (usize, u32, u8) = sql_tag_at(line, hit);
        if tag_end > hit && tag_hash == state.extra && tag_len == state.delim {
            push_span(spans, tag_end, TokenKind::StringLit);
            *state = lex_state_normal();
            return tag_end;
        }
        i = hit + 1;
    }
    push_span(spans, n, TokenKind::StringLit);
    n
}

/// Double quotes and backticks both escape the delimiter by doubling it.
pub fn sql_ident_end(line: &[u8], at: usize) -> usize {
    let q = line[at];
    let mut i = at + 1;
    while i < line.len() {
        let hit = find_byte(line, i, line.len(), q);
        if hit >= line.len() {
            return line.len();
        }
        if hit + 1 == line.len() || line[hit + 1] != q {
            return hit + 1;
        }
        i = hit + 2;
    }
    line.len()
}

/// Case-insensitive SQL word classification by length bucket.
pub fn sql_ident_kind(line: &[u8], from: usize, to: usize) -> TokenKind {
    let slen: usize = to - from;
    if !(2..=11).contains(&slen) || from > line.len() || slen > line.len() - from {
        return TokenKind::Plain;
    }
    let mut buf: [u8; 16] = [0; 16];
    kw_to_upper16(line, from, slen, &mut buf);
    let tag: u8 = match slen {
        2 => kw_tag::<2>(&buf, 0, b"ASKBYKINKISKONKORK"),
        3 => kw_tag::<3>(&buf, 0, b"ALLKANDKASCKAVGFENDKINTTKEYKMAXFMINFNOTKNOWFSETKSUMF"),
        4 => kw_tag::<4>(&buf, 0, b"BLOBTCASEKCASTFCHARTDATETDESCKDROPKELSEKFROMKFULLKINTOKJOINKJSONTLASTKLEFTKLIKEKNULLVTEXTTTHENKTIMETTRUEVUUIDTVIEWKWHENKWITHK"),
        5 => kw_tag::<5>(&buf, 0, b"ALTERKBEGINKBYTEATCHECKKCOUNTFCROSSKFALSEVFIRSTKFLOATTGROUPKILIKEKINDEXKINNERKJSONBTLIMITKLOWERFNULLSKORDERKOUTERKRIGHTKTABLEKUNIONKUPPERFWHEREK"),
        6 => kw_tag::<6>(&buf, 0, b"BIGINTTCOMMITKCONCATFCREATEKDELETEKDOUBLETEXISTSKHAVINGKINSERTKOFFSETKSCHEMAKSELECTKSERIALTUNIQUEKUPDATEKVALUESK"),
        7 => kw_tag::<7>(&buf, 0, b"BETWEENKBOOLEANTDECIMALTDEFAULTKFOREIGNKINTEGERTNUMERICTPRIMARYKVARCHART"),
        8 => kw_tag::<8>(&buf, 0, b"COALESCEFDATABASEKDISTINCTKROLLBACKKSMALLINTT"),
        9 => kw_tag::<9>(&buf, 0, b"RECURSIVEKRETURNINGKSUBSTRINGFTIMESTAMPT"),
        10 => kw_tag::<10>(&buf, 0, b"CONSTRAINTKREFERENCESK"),
        11 if slice_eq_b(&buf, 0, 11, b"TRANSACTION") => { b'K' },
        _ => 0u8,
    };
    kw_tag_kind(tag)
}

/// Byte length of a SQL operator starting at `at`, or 0 for a single byte.
pub fn sql_operator_len(line: &[u8], at: usize) -> usize {
    let n: usize = line.len();
    if at + 3 <= n && line[at] == b'-' && line[at + 1] == b'>' && line[at + 2] == b'>' {
        return 3;
    }
    if at + 2 <= n {
        let a: u8 = line[at];
        let b: u8 = line[at + 1];
        if a == b'<' && (b == b'>' || b == b'=' || b == b'<') {
            return 2;
        }
        if a == b'>' && (b == b'=' || b == b'>') {
            return 2;
        }
        if a == b'!' && b == b'=' {
            return 2;
        }
        if a == b'|' && b == b'|' {
            return 2;
        }
        if a == b':' && b == b':' {
            return 2;
        }
        if a == b'-' && b == b'>' {
            return 2;
        }
        if a == b'#' && b == b'>' {
            return 2;
        }
    }
    0
}

/// Lex one SQL source line, carrying block-comment, string and dollar-quote state.
pub fn lex_sql_line<T: Tokens>(line: &[u8], state: &mut LexState, spans: &mut T) {
    let n: usize = line.len();
    if n == 0 {
        return;
    }
    let mut i: usize = 0;
    if state.mode == LexMode::BlockComment {
        let hit: usize = sql_block_close(line, 0);
        if hit >= n {
            push_span(spans, n, TokenKind::Comment);
            return;
        }
        push_span(spans, hit + 2, TokenKind::Comment);
        state.mode = LexMode::Normal;
        i = hit + 2;
    } else if state.mode == LexMode::SqlSingle {
        let after: usize = sql_squote_scan(line, 0, state.delim == 1, state, spans);
        if state.mode == LexMode::SqlSingle {
            return;
        }
        i = after;
    } else if state.mode == LexMode::SqlDollar {
        let after: usize = sql_dollar_scan(line, 0, state, spans);
        if state.mode == LexMode::SqlDollar {
            return;
        }
        i = after;
    }
    while i < n {
        let b: u8 = line[i];
        if b == b' ' || b == b'\t' {
            let e: usize = scan_hspace(line, i);
            push_span(spans, e, TokenKind::Plain);
            i = e;
            continue;
        }
        if b == b'-' && i + 1 < n && line[i + 1] == b'-' {
            push_span(spans, n, TokenKind::Comment);
            return;
        }
        if b == b'/' && i + 1 < n && line[i + 1] == b'*' {
            let hit: usize = sql_block_close(line, i + 2);
            if hit >= n {
                push_span(spans, n, TokenKind::Comment);
                state.mode = LexMode::BlockComment;
                return;
            }
            push_span(spans, hit + 2, TokenKind::Comment);
            i = hit + 2;
            continue;
        }
        // `E'...'` / `e'...'`: PostgreSQL escape strings, where a backslash protects the byte
        // after it. `state.delim` remembers that across a line break.
        if (b == b'E' || b == b'e') && i + 1 < n && line[i + 1] == b'\'' {
            push_span(spans, i + 2, TokenKind::StringLit);
            state.mode = LexMode::SqlSingle;
            state.delim = 1;
            let e: usize = sql_squote_scan(line, i + 2, true, state, spans);
            if state.mode == LexMode::SqlSingle {
                return;
            }
            i = e;
            continue;
        }
        if b == b'\'' {
            push_span(spans, i + 1, TokenKind::StringLit);
            state.mode = LexMode::SqlSingle;
            state.delim = 0;
            let e: usize = sql_squote_scan(line, i + 1, false, state, spans);
            if state.mode == LexMode::SqlSingle {
                return;
            }
            i = e;
            continue;
        }
        if b == b'"' || b == b'`' {
            i = sql_ident_end(line, i);
            push_span(
                spans,
                i,
                if b == b'`' {
                    TokenKind::Tag
                } else {
                    TokenKind::StringLit
                },
            );
            continue;
        }
        if b == b'$' {
            let (e, h, l): (usize, u32, u8) = sql_tag_at(line, i);
            if e > i {
                push_span(spans, e, TokenKind::StringLit);
                state.mode = LexMode::SqlDollar;
                state.extra = h;
                state.delim = l;
                let after: usize = sql_dollar_scan(line, e, state, spans);
                if state.mode == LexMode::SqlDollar {
                    return;
                }
                i = after;
                continue;
            }
            push_span(spans, i + 1, TokenKind::Variable);
            i += 1;
            continue;
        }
        if b == b':' && i + 1 < n && is_ident_start(line[i + 1]) {
            let e: usize = scan_ident(line, i + 1);
            push_span(spans, e, TokenKind::Variable);
            i = e;
            continue;
        }
        if b == b'?' {
            push_span(spans, i + 1, TokenKind::Variable);
            i += 1;
            continue;
        }
        if is_ident_start(b) {
            let e: usize = scan_ident(line, i);
            if T::LIVE {
                let mut k = sql_ident_kind(line, i, e);
                if k == TokenKind::Plain {
                    let p = scan_hspace(line, e);
                    if p < n && line[p] == b'(' {
                        k = TokenKind::Function
                    }
                }
                push_span(spans, e, k);
            }
            i = e;
            continue;
        }
        if is_digit(b) || (b == b'.' && i + 1 < n && is_digit(line[i + 1])) {
            let e: usize = scan_number(line, i);
            push_span(spans, e, TokenKind::Number);
            i = e;
            continue;
        }
        if b >= 0x80 {
            push_span(spans, i + 1, TokenKind::Plain);
            i += 1;
            continue;
        }
        let oplen: usize = sql_operator_len(line, i);
        if oplen > 1 {
            push_span(spans, i + oplen, TokenKind::Operator);
            i += oplen;
            continue;
        }
        if b == b'(' || b == b')' || b == b',' || b == b';' || b == b'.' || b == b'[' || b == b']' {
            push_span(spans, i + 1, TokenKind::Punctuation);
            i += 1;
            continue;
        }
        push_span(spans, i + 1, TokenKind::Operator);
        i += 1;
    }
    push_span(spans, n, TokenKind::Plain);
}
