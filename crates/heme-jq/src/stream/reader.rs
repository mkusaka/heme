//! `apps/bjq/stream/reader.blood`.
use crate::*;

/// One incremental token consumer serves --stream, --seq, `input`, and the
/// cold path for syntax that jq accepts beyond strict JSON. A streaming frame
/// retains only its current key/index. Keys need not be unique: --stream
/// observes both occurrences, while a materialized object keeps the last.
#[derive(Clone, Copy, Debug)]
pub(crate) enum JsonMode {
    Values,
    Events,
    Errors,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LexState {
    Normal,
    Bare,
    String,
    Escaped,
    SeekRecord,
    Resync,
    SkipLine,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum JsonPhase {
    Empty,
    AfterComma,
    Child,
}

#[derive(Debug)]
pub(crate) enum JsonSlot {
    Index(u64),
    Key,
    Field(Str),
}

#[derive(Debug)]
pub(crate) struct JsonLevel {
    // Stack through this container. A pending field name occupies the next slot.
    pub(crate) slots: u64,
    pub(crate) slot: JsonSlot,
    pub(crate) phase: JsonPhase,
    pub(crate) keys: Vec<Str>,
    pub(crate) values: Vec<Value>,
}

#[derive(Debug)]
pub(crate) struct JsonReader {
    pub(crate) mode: JsonMode,
    pub(crate) seq: bool,
    pub(crate) cap: u64,
    pub(crate) line: u64,
    pub(crate) col: u64,
    pub(crate) skipped_lines: u64,
    pub(crate) state: LexState,
    pub(crate) token: Bytes,
    pub(crate) levels: Vec<JsonLevel>,
    pub(crate) pending: Option<Value>,
    pub(crate) ready: Vec<Value>,
    pub(crate) last_ws: bool,
    pub(crate) ended: bool,
    pub(crate) abandoned: bool,
}

pub(crate) fn json_reader(mode: JsonMode, seq: bool, cap: u64) -> JsonReader {
    JsonReader {
        mode,
        seq,
        cap,
        state: if seq {
            LexState::SeekRecord
        } else {
            LexState::Normal
        },
        token: Bytes::new(),
        levels: Vec::new(),
        ready: Vec::new(),
        line: 1,
        col: 0,
        skipped_lines: 0,
        pending: None,
        last_ws: false,
        ended: false,
        abandoned: false,
    }
}

pub(crate) fn reset_reader(r: &mut JsonReader, state: LexState) {
    r.state = state;
    r.last_ws = false;
    r.token.clear();
    r.levels.truncate(0);
    r.pending = None;
    r.ready.truncate(0);
}

pub(crate) fn syntax(r: &JsonReader, msg: &str) -> Fault {
    parse_fault(&rt::text(&[
        &msg,
        &" at line ",
        &r.line,
        &", column ",
        &r.col,
    ]))
}

pub(crate) fn reader_path(r: &JsonReader) -> Value {
    let mut path = Vec::new();
    buf_reserve(&mut path, r.levels.len() as u64);
    for level in r.levels.iter() {
        path.push_grown(match &level.slot {
            JsonSlot::Index(at) => number_of_u64(*at),
            JsonSlot::Key => Value::Null,
            JsonSlot::Field(name) => Value::Str(rt::owned(&name)),
        });
    }
    list_of(path)
}

pub(crate) fn json_atom(data: &[u8], eof: bool) -> Result<Value, Fault> {
    let text = rt::text::from_utf8_lossy(data);
    if text == "true" {
        return Ok(Value::Bool(true));
    }
    if text == "false" {
        return Ok(Value::Bool(false));
    }
    if text == "null" {
        return Ok(Value::Null);
    }
    Ok(match loose_number(&before_nul(&text)) {
        Ok(v) => v,
        Err(Fault { .. }) => {
            let literal = !text.is_empty()
                && (text.as_bytes()[0] == b't'
                    || text.as_bytes()[0] == b'f'
                    || (text.len() > 1
                        && text.as_bytes()[0] == b'n'
                        && text.as_bytes()[1] == b'u'));
            let msg: &str = if literal {
                "Invalid literal"
            } else {
                "Invalid numeric literal"
            };
            return Err(parse_fault(
                &(if eof {
                    rt::str_concat(msg, " at EOF")
                } else {
                    rt::owned(&msg)
                }),
            ));
        }
    })
}

/// A malformed quoted token is reported at its closing quote, naming the first invalid
/// control byte, escape letter, `\uXXXX`, or unpaired high surrogate in left-to-right order.
pub(crate) fn quote_error(data: &[u8]) -> Str {
    let end = if !data.is_empty() {
        data.len() as u64 - 1
    } else {
        0
    };
    let mut i = 1u64;
    while i < end {
        if data[i as usize] < 32 {
            return Str::lit(
                "Invalid string: control characters from U+0000 through U+001F must be escaped",
            );
        }
        if data[i as usize] == b'\\' {
            i += 1;
            let c = data[i as usize];
            if c == b'u' {
                if i + 5 > end {
                    return Str::lit("Invalid \\uXXXX escape");
                }
                let Some(hi) = rt::json::decode_hex4(data, i + 1) else {
                    return Str::lit("Invalid characters in \\uXXXX escape");
                };
                i += 5;
                if is_high_surrogate(hi) {
                    if matches!(decode_surrogate_pair(hi, &data[..end as usize], i), None) {
                        return Str::from(PAIR_ERROR);
                    }
                    i += 6;
                }
                continue;
            } else if !rt::json::is_simple_escape(c) {
                return Str::lit("Invalid escape");
            }
        }
        i += 1;
    }
    Str::lit("Invalid string")
}

pub(crate) fn json_string(data: &[u8]) -> Result<Value, Fault> {
    if bad_pair(data).is_some() {
        return Err(parse_fault(&quote_error(data)));
    }
    let mut at = 0u64;
    let raw = match rt::json::get_str_bytes(data, &mut at) {
        Ok(v) => v,
        Err(Bad { .. }) => return Err(parse_fault(&quote_error(data))),
    };
    Ok(Value::Str(jq_text(&raw)))
}

/// Inside a container defer a scalar until its delimiter. A missing
/// separator must not leak an uncommitted value onto the event stream.
pub(crate) fn reader_scalar(r: &mut JsonReader, v: Value, eof: bool) -> Result<(), Fault> {
    let n = r.levels.len() as u64;
    if matches!(r.pending, Some(_))
        || (n != 0 && matches!(r.levels[(n - 1) as usize].phase, JsonPhase::Child))
    {
        return Err(syntax(
            r,
            if eof {
                "Expected separator between values at EOF"
            } else {
                "Expected separator between values"
            },
        ));
    }
    if n != 0 {
        r.pending = Some(v);
        Ok(())
    } else if matches!(r.mode, JsonMode::Values) {
        r.ready.push_grown(v);
        Ok(())
    } else {
        r.ready.push_grown(event_pair(reader_path(r), v));
        Ok(())
    }
}

pub(crate) fn reader_field(r: &mut JsonReader) -> Result<(), Fault> {
    let n = r.levels.len() as u64;
    if matches!(r.mode, JsonMode::Values) {
        if n == 0
            || (matches!(r.pending, None)
                && !matches!(r.levels[(n - 1) as usize].phase, JsonPhase::Child))
        {
            return Err(syntax(r, "Expected string key before ':'"));
        }
        if !matches!(r.levels[(n - 1) as usize].slot, JsonSlot::Key) {
            return Err(syntax(r, "':' not as part of an object"));
        }
    } else if n == 0 || matches!(r.levels[(n - 1) as usize].slot, JsonSlot::Index(_)) {
        return Err(syntax(r, "':' not as part of an object"));
    }
    let value = std::mem::take(&mut r.pending);
    r.pending = None;
    let Some(v) = &value else {
        return Err(syntax(r, "Expected string key before ':'"));
    };
    let Value::Str(name) = v else {
        return Err(syntax(r, "Object keys must be strings"));
    };
    r.levels[(n - 1) as usize].slot = JsonSlot::Field(rt::owned(&name));
    Ok(())
}

pub(crate) fn attach_value(level: &mut JsonLevel, v: Value) {
    if let JsonSlot::Field(name) = &level.slot {
        level.keys.push_grown(rt::owned(&name));
    }
    level.values.push_grown(v);
}

pub(crate) fn complete_item(r: &mut JsonReader, top: u64) -> Result<(), Fault> {
    if matches!(r.levels[top as usize].phase, JsonPhase::Child) {
        return Ok(());
    }
    let pending = std::mem::take(&mut r.pending);
    r.pending = None;
    let Some(v) = pending else {
        return Err(syntax(r, "Expected value before ','"));
    };
    if matches!(r.levels[top as usize].slot, JsonSlot::Key) {
        return Err(syntax(r, "Objects must consist of key:value pairs"));
    }
    if matches!(r.mode, JsonMode::Values) {
        attach_value(&mut r.levels[top as usize], v);
        Ok(())
    } else {
        r.ready.push_grown(event_pair(reader_path(r), v));
        Ok(())
    }
}

pub(crate) fn reader_comma(r: &mut JsonReader) -> Result<(), Fault> {
    let n = r.levels.len() as u64;
    if n == 0 {
        return Err(syntax(r, "Expected value before ','"));
    }
    let top = n - 1;
    complete_item(r, top)?;
    r.levels[top as usize].slot = match &r.levels[top as usize].slot {
        JsonSlot::Index(at) => JsonSlot::Index(*at + 1),
        _ => JsonSlot::Key,
    };
    r.levels[top as usize].phase = JsonPhase::AfterComma;
    Ok(())
}

pub(crate) fn reader_close(r: &mut JsonReader, array: bool) -> Result<(), Fault> {
    let n = r.levels.len() as u64;
    let shape: &str = if array {
        "Unmatched ']'"
    } else {
        "Unmatched '}'"
    };
    if n == 0 {
        return Err(syntax(
            r,
            &(if matches!(r.mode, JsonMode::Values) {
                rt::owned(&shape)
            } else {
                rt::str_concat(shape, " at the top-level")
            }),
        ));
    }
    let top = n - 1;
    let phase = r.levels[top as usize].phase;
    let none = matches!(r.pending, None);
    if matches!(r.mode, JsonMode::Values)
        && array != matches!(r.levels[top as usize].slot, JsonSlot::Index(_))
    {
        if !array && (!none || matches!(phase, JsonPhase::Child)) {
            return Err(syntax(r, "Objects must consist of key:value pairs"));
        }
        return Err(syntax(r, shape));
    }
    if none
        && matches!(phase, JsonPhase::AfterComma)
        && !matches!(r.levels[top as usize].slot, JsonSlot::Field(_))
    {
        if array {
            return Err(syntax(r, "Expected another array element"));
        }
        if matches!(r.mode, JsonMode::Values) {
            return Err(syntax(r, "Expected another key-value pair"));
        }
        return Err(syntax(r, "Expected another key:value pair"));
    }
    if array != matches!(r.levels[top as usize].slot, JsonSlot::Index(_)) {
        if array {
            return Err(syntax(r, "Unmatched ']' in the middle of an object"));
        }
        return Err(syntax(r, "Unmatched '}' in the middle of an array"));
    }
    if none
        && !matches!(phase, JsonPhase::Child)
        && matches!(r.levels[top as usize].slot, JsonSlot::Field(_))
    {
        return Err(syntax(
            r,
            if matches!(r.mode, JsonMode::Values) {
                shape
            } else {
                "Missing value in key:value pair"
            },
        ));
    }
    let empty = none && matches!(phase, JsonPhase::Empty);
    if !empty {
        complete_item(r, top)?;
        if !matches!(r.mode, JsonMode::Values) {
            r.ready.push_grown(event_mark(reader_path(r)));
        }
    }
    let level = r.levels.pop().expect("pop of an empty buffer");
    let key = top > 0 && matches!(r.levels[(top - 1) as usize].slot, JsonSlot::Key);
    if top > 0 && !key {
        r.levels[(top - 1) as usize].phase = JsonPhase::Child;
    }
    if empty || matches!(r.mode, JsonMode::Values) {
        let value: Value = if array {
            Value::List(level.values)
        } else {
            decoded_object(level.keys, level.values)
        };
        if !matches!(r.mode, JsonMode::Values) {
            r.ready.push_grown(event_pair(reader_path(r), value));
        } else if top == 0 {
            r.ready.push_grown(value);
        } else if key {
            r.pending = Some(value);
        } else {
            attach_value(&mut r.levels[(top - 1) as usize], value);
        }
    }
    // The stack output slot pops the last scalar before its closing mark.
    if r.ready.len() == 2 {
        r.ready.swap(0, 1);
    };
    Ok(())
}

pub(crate) fn reader_open(r: &mut JsonReader, array: bool) -> Result<(), Fault> {
    let n = r.levels.len() as u64;
    let held = if n == 0 {
        0u64
    } else if matches!(r.levels[(n - 1) as usize].slot, JsonSlot::Field(_)) {
        r.levels[(n - 1) as usize].slots + 1
    } else {
        r.levels[(n - 1) as usize].slots
    };
    if matches!(r.mode, JsonMode::Values) {
        if held >= r.cap {
            return Err(syntax(r, "Exceeds depth limit for parsing"));
        }
    } else if n >= MAX_TREE_DEPTH {
        return Err(syntax(r, "nesting depth limit exceeded"));
    }
    if matches!(r.pending, Some(_))
        || (n > 0 && matches!(r.levels[(n - 1) as usize].phase, JsonPhase::Child))
    {
        return Err(syntax(
            r,
            if matches!(r.mode, JsonMode::Values) {
                "Expected separator between values"
            } else {
                "Expected a separator between values"
            },
        ));
    }
    if !matches!(r.mode, JsonMode::Values)
        && n > 0
        && matches!(r.levels[(n - 1) as usize].slot, JsonSlot::Key)
    {
        let after: &str = if matches!(r.levels[(n - 1) as usize].phase, JsonPhase::Empty) {
            "'{'"
        } else {
            "',' in object"
        };
        let found: &str = if array { "[" } else { "{" };
        return Err(syntax(
            r,
            &rt::text(&[
                &"Expected string key after ",
                &after,
                &", not '",
                &found,
                &"'",
            ]),
        ));
    }
    let slot: JsonSlot = if array {
        JsonSlot::Index(0)
    } else {
        JsonSlot::Key
    };
    r.levels.push_grown(JsonLevel {
        slot,
        slots: held + 1,
        keys: Vec::new(),
        values: Vec::new(),
        phase: JsonPhase::Empty,
    });
    Ok(())
}

pub(crate) fn finish_atom(r: &mut JsonReader, eof: bool) -> Result<(), Fault> {
    let value = match json_atom(&r.token, eof) {
        Ok(v) => v,
        Err(Fault { msg, .. }) => return Err(syntax(r, &msg)),
    };
    if r.seq
        && matches!(r.mode, JsonMode::Values)
        && eof
        && matches!(value, Value::Number(_))
        && r.levels.is_empty()
    {
        return Err(syntax(
            r,
            "Potentially truncated top-level numeric value at EOF",
        ));
    }
    r.token.clear();
    r.state = LexState::Normal;
    reader_scalar(r, value, eof)
}

pub(crate) fn reader_byte(r: &mut JsonReader, c: u8) -> Result<(), Fault> {
    // jq discards the rest of a rejected physical line without feeding
    // it back to the JSON parser or advancing that parser's coordinates;
    // count its newline separately so input_line_number stays physical.
    if matches!(r.state, LexState::SkipLine) {
        if c == b'\n' {
            r.skipped_lines += 1;
            r.state = LexState::Normal;
        }
        return Ok(());
    }
    if c == b'\n' {
        r.line += 1;
        r.col = 0;
    } else {
        r.col += 1;
    }
    let prev_ws = r.last_ws;
    if r.seq && c == 30 {
        if !matches!(r.mode, JsonMode::Values) {
            if !r.levels.is_empty() {
                return Err(syntax(r, "Truncated value"));
            }
            if matches!(r.state, LexState::Bare) {
                finish_atom(r, false)?;
                return Ok(());
            }
            if matches!(r.state, LexState::String | LexState::Escaped) {
                let body = &r.token[..];
                let inner = if !body.is_empty() {
                    &body[1..body.len()]
                } else {
                    body
                };
                if matches!(r.state, LexState::Escaped) || !inner.is_empty() {
                    let msg: Str = match 'try_3: {
                        let _ = match json_atom(inner, false) {
                            Ok(v) => v,
                            Err(e) => break 'try_3 Err(e),
                        };
                        Ok(Str::lit("Truncated value"))
                    } {
                        Ok(v) => v,
                        Err(Fault { msg: m, .. }) => m,
                    };
                    return Err(syntax(r, &msg));
                }
            }
            reset_reader(r, LexState::Normal);
            return Ok(());
        }
        if matches!(r.state, LexState::String | LexState::Escaped) {
            if matches!(r.state, LexState::Escaped) || r.token.len() > 1 {
                return Err(syntax(r, "Truncated value"));
            }
            reset_reader(r, LexState::Normal);
            return Ok(());
        }
        if !prev_ws && !r.levels.is_empty() {
            return Err(syntax(r, "Truncated value"));
        }
        if matches!(r.state, LexState::Bare) {
            let is_num = match 'try_4: {
                Ok(matches!(
                    match json_atom(&r.token, false) {
                        Ok(v) => v,
                        Err(e) => break 'try_4 Err(e),
                    },
                    Value::Number(_)
                ))
            } {
                Ok(v) => v,
                Err(Fault { .. }) => false,
            };
            return Err(syntax(
                r,
                if is_num {
                    "Potentially truncated top-level numeric value"
                } else {
                    "Truncated value"
                },
            ));
        }
        reset_reader(r, LexState::Normal);
        return Ok(());
    }
    match r.state {
        LexState::SeekRecord | LexState::Resync => return Ok(()),
        LexState::String | LexState::Escaped => {
            r.last_ws = false;
            rt::push_byte(&mut r.token, c);
            if matches!(r.state, LexState::Escaped) {
                r.state = LexState::String;
            } else if c == b'\\' {
                r.state = LexState::Escaped;
            } else if c == b'"' {
                let v = match json_string(&r.token) {
                    Ok(v) => v,
                    Err(Fault { msg, .. }) => return Err(syntax(r, &msg)),
                };
                r.state = LexState::Normal;
                r.token.clear();
                reader_scalar(r, v, false)?;
            }
            return Ok(());
        }
        _ => {}
    }
    let space = is_json_space(c);
    r.last_ws = space;
    if !space
        && c != b'['
        && c != b']'
        && c != b'{'
        && c != b'}'
        && c != b':'
        && c != b','
        && c != b'"'
    {
        r.state = LexState::Bare;
        rt::push_byte(&mut r.token, c);
        return Ok(());
    }
    if matches!(r.state, LexState::Bare) {
        finish_atom(r, false)?;
    }
    if c == b'"' {
        r.state = LexState::String;
        rt::push_byte(&mut r.token, c);
    } else if c == b':' {
        reader_field(r)?;
    } else if c == b',' {
        reader_comma(r)?;
    } else if c == b'[' || c == b'{' {
        reader_open(r, c == b'[')?;
    } else if c == b']' || c == b'}' {
        reader_close(r, c == b']')?;
    };
    Ok(())
}

pub(crate) fn reader_end(r: &mut JsonReader) -> Result<(), Fault> {
    r.ended = true;
    if matches!(r.state, LexState::SeekRecord) && (r.line != 1 || r.col != 0 || r.abandoned) {
        return Err(syntax(r, "Unfinished abandoned text at EOF"));
    }
    if matches!(r.state, LexState::Bare) {
        finish_atom(r, true)?;
    }
    if matches!(r.state, LexState::String | LexState::Escaped) {
        return Err(syntax(r, "Unfinished string at EOF"));
    }
    if !r.levels.is_empty() {
        return Err(syntax(r, "Unfinished JSON term at EOF"));
    };
    Ok(())
}

#[inline(always)]
pub(crate) fn is_reader_delim(d: u8) -> bool {
    is_json_space(d)
        || d == b'['
        || d == b']'
        || d == b'{'
        || d == b'}'
        || d == b':'
        || d == b','
        || d == b'"'
}

/// Top-level bare scalars must not short-circuit ahead of `: , ] }` because
/// `reader_byte` rejects those delimiters in the same step before returning an event.
#[inline(always)]
pub(crate) fn is_scalar_delim_at(ln: u64, d: u8) -> bool {
    if ln == 0 {
        is_json_space(d) || d == b'[' || d == b'{' || d == b'"'
    } else {
        is_reader_delim(d)
    }
}

#[inline(always)]
pub(crate) fn reader_emit_scalar_unchecked(r: &mut JsonReader, ln: u64, v: Value) {
    if ln != 0 {
        r.pending = Some(v);
    } else if matches!(r.mode, JsonMode::Values) {
        r.ready.push_grown(v);
    } else {
        r.ready.push_grown(event_pair(reader_path(r), v));
    }
}

/// Stop as soon as a leaf or closing mark is available. Never read past
/// that event to finish a container that a consumer might not need.
pub(crate) fn read_json(
    r: &mut JsonReader,
    data: &[u8],
    at: &mut u64,
    eof: bool,
) -> Result<Option<Value>, Fault> {
    let n: u64 = data.len() as u64;
    while r.ready.is_empty() {
        if *at >= n {
            if eof && !r.ended {
                reader_end(r)?;
                continue;
            }
            return Ok(None);
        }
        if !r.seq && matches!(r.state, LexState::Normal) {
            let mut c: u8 = data[*at as usize];
            if is_json_space(c) {
                r.last_ws = true;
                loop {
                    if c == b'\n' {
                        r.line = r.line.wrapping_add(1);
                        r.col = 0;
                    } else {
                        r.col = r.col.wrapping_add(1);
                    }
                    *at = (*at).wrapping_add(1);
                    if *at >= n {
                        break;
                    }
                    c = data[*at as usize];
                    if !is_json_space(c) {
                        break;
                    }
                }
                continue;
            }
            if c == b'"' {
                let stop: u64 = rt::json::stop_at(data, (*at).wrapping_add(1));
                if stop < n && data[stop as usize] == b'"' {
                    let ln: u64 = r.levels.len() as u64;
                    if matches!(r.pending, None)
                        && (ln == 0
                            || !matches!(
                                r.levels[ln.wrapping_sub(1) as usize].phase,
                                JsonPhase::Child
                            ))
                    {
                        let s: Str = if stop == (*at).wrapping_add(1) {
                            Str::new()
                        } else {
                            bytes_to_str(&data[(*at).wrapping_add(1) as usize..stop as usize])
                                .unwrap_or_default()
                        };
                        let end: u64 = stop.wrapping_add(1);
                        r.last_ws = false;
                        if ln > 0
                            && matches!(r.levels[ln.wrapping_sub(1) as usize].slot, JsonSlot::Key)
                            && end < n
                            && data[end as usize] == b':'
                        {
                            r.col = r.col.wrapping_add(end.wrapping_sub(*at).wrapping_add(1));
                            *at = end.wrapping_add(1);
                            r.levels[ln.wrapping_sub(1) as usize].slot = JsonSlot::Field(s);
                        } else {
                            r.col = r.col.wrapping_add(end.wrapping_sub(*at));
                            *at = end;
                            reader_emit_scalar_unchecked(r, ln, Value::Str(s));
                        }
                        continue;
                    }
                }
            } else if c == b',' {
                r.col = r.col.wrapping_add(1);
                *at = (*at).wrapping_add(1);
                r.last_ws = false;
                reader_comma(r)?;
                continue;
            } else if c == b':' {
                r.col = r.col.wrapping_add(1);
                *at = (*at).wrapping_add(1);
                r.last_ws = false;
                reader_field(r)?;
                continue;
            } else if c == b'{' || c == b'[' {
                r.col = r.col.wrapping_add(1);
                *at = (*at).wrapping_add(1);
                r.last_ws = false;
                reader_open(r, c == b'[')?;
                continue;
            } else if c == b'}' || c == b']' {
                r.col = r.col.wrapping_add(1);
                *at = (*at).wrapping_add(1);
                r.last_ws = false;
                reader_close(r, c == b']')?;
                continue;
            } else {
                let ln: u64 = r.levels.len() as u64;
                if matches!(r.pending, None)
                    && (ln == 0
                        || !matches!(
                            r.levels[ln.wrapping_sub(1) as usize].phase,
                            JsonPhase::Child
                        ))
                {
                    if c == b't'
                        && (*at).wrapping_add(4) < n
                        && load_u32_le(data, *at) == 0x65757274
                        && is_scalar_delim_at(ln, data[(*at).wrapping_add(4) as usize])
                    {
                        r.col = r.col.wrapping_add(4);
                        *at = (*at).wrapping_add(4);
                        r.last_ws = false;
                        reader_emit_scalar_unchecked(r, ln, Value::Bool(true));
                        continue;
                    }
                    if c == b'f'
                        && (*at).wrapping_add(5) < n
                        && load_u32_le(data, *at) == 0x736c6166
                        && data[(*at).wrapping_add(4) as usize] == b'e'
                        && is_scalar_delim_at(ln, data[(*at).wrapping_add(5) as usize])
                    {
                        r.col = r.col.wrapping_add(5);
                        *at = (*at).wrapping_add(5);
                        r.last_ws = false;
                        reader_emit_scalar_unchecked(r, ln, Value::Bool(false));
                        continue;
                    }
                    if c == b'n'
                        && (*at).wrapping_add(4) < n
                        && load_u32_le(data, *at) == 0x6c6c756e
                        && is_scalar_delim_at(ln, data[(*at).wrapping_add(4) as usize])
                    {
                        r.col = r.col.wrapping_add(4);
                        *at = (*at).wrapping_add(4);
                        r.last_ws = false;
                        reader_emit_scalar_unchecked(r, ln, Value::Null);
                        continue;
                    }
                    if c == b'0'
                        && (*at).wrapping_add(1) < n
                        && is_scalar_delim_at(ln, data[(*at).wrapping_add(1) as usize])
                    {
                        r.col = r.col.wrapping_add(1);
                        *at = (*at).wrapping_add(1);
                        r.last_ws = false;
                        reader_emit_scalar_unchecked(
                            r,
                            ln,
                            Value::Number(Number {
                                text: Str::lit("0"),
                            }),
                        );
                        continue;
                    }
                    if c >= b'1' && c <= b'9' {
                        let mut p: u64 = (*at).wrapping_add(1);
                        let lim: u64 = if (*at).wrapping_add(18) < n {
                            (*at).wrapping_add(18)
                        } else {
                            n
                        };
                        while p < lim && data[p as usize] >= b'0' && data[p as usize] <= b'9' {
                            p = p.wrapping_add(1);
                        }
                        if p < n && is_scalar_delim_at(ln, data[p as usize]) {
                            let txt: Str = bytes_to_str(&data[*at as usize..p as usize])
                                .unwrap_or_else(|_| Str::lit("0"));
                            r.col = r.col.wrapping_add(p.wrapping_sub(*at));
                            *at = p;
                            r.last_ws = false;
                            reader_emit_scalar_unchecked(
                                r,
                                ln,
                                Value::Number(Number { text: txt }),
                            );
                            continue;
                        }
                    }
                }
            }
        }
        let c = data[*at as usize];
        *at = (*at).wrapping_add(1);
        reader_byte(r, c)?;
    }
    Ok(Some(r.ready.pop().expect("pop of an empty buffer")))
}

pub(crate) fn loose_single(data: &[u8], cap: u64) -> Result<Value, Fault> {
    let mut reader = json_reader(JsonMode::Values, false, cap.min(MAX_DOCUMENT_DEPTH));
    let mut at = 0u64;
    let Some(v) = read_json(&mut reader, data, &mut at, true)? else {
        return Err(parse_fault("Expected JSON value"));
    };
    if matches!(read_json(&mut reader, data, &mut at, true)?, Some(_)) {
        return Err(parse_fault("Unexpected extra JSON values"));
    }
    Ok(v)
}
