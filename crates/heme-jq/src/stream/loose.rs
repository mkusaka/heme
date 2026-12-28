//! `apps/bjq/stream/loose.blood`.
use crate::*;

/// A document takes the strict zero-copy path until `Framer` refuses it.
/// Then only that document switches to jq tokens. Preserve the first
/// chunk's coordinates and the already-buffered prefix across the switch.
#[derive(Debug)]
pub(crate) struct Fallback {
    pub(crate) reader: JsonReader,
    pub(crate) active: bool,
    pub(crate) line: u64,
    pub(crate) col: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadFrame {
    Value { span: ValueSpan, consumed: u64 },
    Relaxed(u64),
    NeedMore,
    Eof,
    TooLarge(u64),
}

pub(crate) fn dangling_scalar(doc: &[u8], data: &[u8], end: u64) -> bool {
    if end == data.len() as u64
        || doc.is_empty()
        || doc[0] == b'{'
        || doc[0] == b'['
        || doc[0] == b'"'
    {
        return false;
    }
    !is_json_space(data[end as usize])
        && data[end as usize] != b'{'
        && data[end as usize] != b'['
        && data[end as usize] != b'"'
}

/// Resume the strict reader after a relaxed value, even for adjacent
/// documents such as `+1{}`. A comma or close belonging to the surrounding
/// root array ends a scalar, but remains for the outer iterator to consume.
pub(crate) fn read_record(
    r: &mut JsonReader,
    data: &[u8],
    eof: bool,
    row_end: bool,
) -> Result<ReadFrame, Fault> {
    let mut at = 0u64;
    while r.ready.is_empty() {
        if at == data.len() as u64 {
            if row_end && matches!(r.state, LexState::Bare) {
                r.col += 1;
                finish_atom(r, false)?;
            } else if eof {
                reader_end(r)?;
            } else {
                return Ok(ReadFrame::NeedMore);
            }
            if r.ready.is_empty() {
                return Ok(ReadFrame::Eof);
            }
            break;
        }
        let c = data[at as usize];
        if r.levels.is_empty()
            && matches!(r.state, LexState::Bare)
            && (c == b'[' || c == b'{' || c == b'"')
        {
            finish_atom(r, false)?;
            break;
        }
        reader_byte(r, c)?;
        at += 1;
    }
    Ok(ReadFrame::Relaxed(at))
}

pub(crate) fn read_frame(
    f: &mut Framer,
    fallback: &mut Fallback,
    data: &[u8],
    eof: bool,
    row_end: bool,
    preceding: &[u8],
    line: u64,
    col: u64,
    cap: u64,
) -> Result<ReadFrame, Fault> {
    if !fallback.active {
        let idle = f.is_idle();
        let seen = f.buffered_len();
        match f.feed_eof(data, eof || row_end) {
            FeedResult::Value { span, consumed } => {
                if dangling_scalar(f.value(data, span), data, consumed) {
                    let (ln, start) = advance_pos(preceding, line, col);
                    let (end_line, end_col) = advance_pos(&data[..consumed as usize], ln, start);
                    let sep = data[consumed as usize];
                    let what: &str = if sep == b',' {
                        "Expected value before ','"
                    } else if sep == b':' {
                        "Expected string key before ':'"
                    } else if sep == b']' {
                        "Unmatched ']'"
                    } else if sep == b'}' {
                        "Unmatched '}'"
                    } else {
                        "Invalid numeric literal"
                    };
                    return Err(parse_fault(&rt::text(&[
                        &what,
                        &" at line ",
                        &end_line,
                        &", column ",
                        &end_col,
                    ])));
                }
                return Ok(ReadFrame::Value { span, consumed });
            }
            FeedResult::NeedMore => {
                if idle {
                    let (ln, start) = advance_pos(preceding, line, col);
                    fallback.line = ln;
                    fallback.col = start;
                }
                return Ok(ReadFrame::NeedMore);
            }
            FeedResult::Eof => return Ok(ReadFrame::Eof),
            FeedResult::Invalid { at, reason } => {
                if matches!(reason, FramerError::ValueTooLarge) {
                    return Ok(ReadFrame::TooLarge(at));
                }
            }
        }
        let (ln, start) = if idle {
            let (p_ln, p_col) = advance_pos(preceding, line, col);
            fallback.line = p_ln;
            fallback.col = p_col;
            (p_ln, p_col)
        } else {
            (fallback.line, fallback.col)
        };
        fallback.reader.line = ln;
        fallback.reader.col = start - 1;
        fallback.reader.ended = false;
        fallback.reader.cap = cap;
        if !idle && seen > 0 {
            let prefix = f.value(data, ValueSpan::Buffered(seen));
            let _ = read_record(&mut fallback.reader, prefix, false, false)?;
        }
        f.reset();
        fallback.active = true;
    }
    let frame = read_record(&mut fallback.reader, data, eof, row_end)?;
    fallback.active = matches!(frame, ReadFrame::NeedMore);
    Ok(frame)
}

pub(crate) fn loose_fail() -> Fault {
    Fault {
        kind: FaultKind::Parse,
        msg: Str::lit("invalid JSON"),
        path: Str::new(),
    }
}

pub(crate) fn loose_nan_word(body: &str) -> bool {
    let start = if !body.is_empty() && body.as_bytes()[0].to_ascii_lowercase() == b's' {
        1u64
    } else {
        0
    };
    if (body.len() as u64) < start + 3 {
        return false;
    }
    if body.as_bytes()[start as usize].to_ascii_lowercase() != b'n'
        || body.as_bytes()[(start + 1) as usize].to_ascii_lowercase() != b'a'
        || body.as_bytes()[(start + 2) as usize].to_ascii_lowercase() != b'n'
    {
        return false;
    }
    let mut i = start + 3;
    while i < body.len() as u64 {
        if body.as_bytes()[i as usize] != b'0' {
            return false;
        }
        i += 1;
    }
    true
}

#[inline]
pub(crate) fn loose_cont(c: u8) -> bool {
    c >= 0x80 && c <= 0xbf
}

/// One UTF-8 scalar read at "i" the way jq's jv_unicode.c reads it: the lead byte fixes the
/// length, and the run must then hold that many continuation bytes spelling a non-surrogate
/// scalar. The answer is (bytes consumed, valid). An invalid run consumes its lead and every
/// continuation byte that followed, and one U+FFFD stands for the whole run, so a<E2><82>b
/// loses two bytes to one replacement while a<ED><A0><80>b loses three.
pub(crate) fn loose_utf8_run(data: &[u8], i: u64) -> (u64, bool) {
    let c: u8 = data[i as usize];
    let want: u64 = if c >= 0xc2 && c <= 0xdf {
        2
    } else if c >= 0xe0 && c <= 0xef {
        3
    } else if c >= 0xf0 && c <= 0xf4 {
        4
    } else {
        1
    };
    if want == 1 {
        return (1, false);
    }
    if want > data.len() as u64 - i {
        return (data.len() as u64 - i, false);
    }
    let mut j: u64 = i + 1;
    let mut got: u64 = 1;
    while got < want && j < data.len() as u64 && loose_cont(data[j as usize]) {
        j += 1;
        got += 1;
    }
    if got < want {
        return (got, false);
    }
    let cp: u32 = if want == 2 {
        (((c & 0x1f) as u32) << 6u32) | (data[(i + 1) as usize] & 0x3f) as u32
    } else if want == 3 {
        (((c & 0x0f) as u32) << 12u32)
            | (((data[(i + 1) as usize] & 0x3f) as u32) << 6u32)
            | (data[(i + 2) as usize] & 0x3f) as u32
    } else {
        (((c & 0x07) as u32) << 18u32)
            | (((data[(i + 1) as usize] & 0x3f) as u32) << 12u32)
            | (((data[(i + 2) as usize] & 0x3f) as u32) << 6u32)
            | (data[(i + 3) as usize] & 0x3f) as u32
    };
    let floor: u32 = if want == 2 {
        0x80
    } else if want == 3 {
        0x800
    } else {
        0x1_0000
    };
    if cp < floor || is_surrogate(cp) || cp > 0x10_ffff {
        return (want, false);
    }
    (want, true)
}

/// jq consumes an ill-formed sequence up to the first non-continuation,
/// or the entire remaining tail if it is shorter than the lead byte promises.
pub(crate) fn jq_text(data: &[u8]) -> Str {
    bytes_to_str(data).unwrap_or_else(|_| replace_invalid(data))
}

pub(crate) fn replace_invalid(data: &[u8]) -> Str {
    let mut out = Bytes::with_capacity(data.len());
    let mut i = 0u64;
    while i < data.len() as u64 {
        if data[i as usize] < 128 {
            rt::push_byte(&mut out, data[i as usize]);
            i += 1;
            continue;
        }
        let (length, valid) = loose_utf8_run(data, i);
        if valid {
            rt::push_bytes(&mut out, &data[i as usize..(i + length) as usize]);
        } else {
            let _ = rt::bytes::bytes_::push_scalar(&mut out, 0xfffd);
        }
        i += length;
    }
    bytes_to_str(&out).unwrap_or_default()
}

pub(crate) fn loose_number(tok: &str) -> Result<Value, Fault> {
    let n: u64 = tok.len() as u64;
    if n == 0 {
        return Err(loose_fail());
    }
    let first: u8 = tok.as_bytes()[0];
    let sign: u8 = if first == b'+' || first == b'-' {
        first
    } else {
        0
    };
    let cut: u64 = if sign == 0 { 0 } else { 1 };
    if cut >= n {
        return Err(loose_fail());
    }
    let body = &tok[cut as usize..n as usize];
    let negative: bool = sign == b'-';
    if loose_nan_word(body) {
        return Ok(number_of(f64::NAN));
    }
    if word_ignoring_case(body, "inf") || word_ignoring_case(body, "infinity") {
        return Ok(number_of(if negative { -1.0 / 0.0 } else { 1.0 / 0.0 }));
    }
    let head: u8 = body.as_bytes()[0];
    if head == b'+' || head == b'-' {
        return Err(loose_fail());
    }
    let text: &str = if negative { tok } else { body };
    let mut p = parser(rt::owned(&text), Vec::new());
    let norm: Str = match p.number_text() {
        Ok(v) => v,
        Err(Fault { .. }) => return Err(loose_fail()),
    };
    if p.at != text.len() as u64 {
        return Err(loose_fail());
    }
    Ok(Value::Number(Number { text: norm }))
}
