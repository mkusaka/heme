//! `apps/bjq/builtins/formats.blood`.
use crate::*;

/// The text a formatter works on: a string as it is, everything else as compact JSON.
pub(crate) fn text_of(v: &Value) -> Str {
    match v {
        Value::Str(value) => rt::owned(&value),
        _ => to_json_text(v),
    }
}

/// A format name is an ordinary argument. Even `@unknown` is a
/// catchable error when evaluated, and `@unknown "plain"` is valid.
pub(crate) fn format_value(input: &Value, arg: &Value) -> Result<Value, Fault> {
    let Value::Str(name) = arg else {
        return Err(runtime(&rt::text(&[
            &describe(arg),
            &" is not a valid format",
        ])));
    };
    let Some(fmt) = formatter_named(name) else {
        return Err(runtime(&rt::text(&[&name, &" is not a valid format"])));
    };
    let mut formatted = Bytes::with_capacity(32);
    push_formatted(&mut formatted, fmt, input)?;
    Ok(Value::Str(bytes_to_str(&formatted).unwrap_or_default()))
}

/// Appends `v` formatted by `@kind`, matching jq's exact bytes.
pub(crate) fn push_formatted(out: &mut Bytes, kind: Formatter, v: &Value) -> Result<(), Fault> {
    match kind {
        Formatter::Text => {
            rt::push_bytes(out, text_of(v).as_bytes());
            Ok(())
        }
        Formatter::Json => {
            rt::push_bytes(out, to_json_text(v).as_bytes());
            Ok(())
        }
        Formatter::Html => {
            push_html(out, &text_of(v));
            Ok(())
        }
        Formatter::Uri => {
            let mut s: Str = Str::new();
            rt::enc::push_percent(&mut s, &text_of(v), PercentSet::Component);
            rt::push_bytes(out, s.as_bytes());
            Ok(())
        }
        Formatter::Base64 => {
            let raw: Vec<u8> = text_of(v).as_bytes().to_vec();
            let mut s: Str = Str::new();
            rt::enc::push_base64(&mut s, &raw, raw.len() as u64, Base64::Standard);
            rt::push_bytes(out, s.as_bytes());
            Ok(())
        }
        Formatter::Base64d => push_base64d(out, &text_of(v)),
        Formatter::Csv => push_row(out, v, false),
        Formatter::Tsv => push_row(out, v, true),
        Formatter::Sh => push_sh(out, v),
    }
}

/// `@base64d` matching jq's decoder: stops at the first `=`, accepts unpadded input (JWTs) and
/// non-zero unused tail bits, rejects a single leftover digit as "trailing base64 byte found",
/// and turns non-UTF-8 bytes into U+FFFD.
pub(crate) fn push_base64d(out: &mut Bytes, s: &str) -> Result<(), Fault> {
    let mut decoded: Vec<u8> = Vec::new();
    let _ = match rt::enc::base64_decode_with(
        s.as_bytes(),
        Base64::StandardNoPad,
        Base64Mode::Lenient,
        &mut decoded,
    ) {
        Ok(v) => v,
        Err(Malformed { at }) => {
            let stop: u64 = rt::bytes::find_byte(s.as_bytes(), 0, s.len() as u64, 61);
            let shown = preview_string(s);
            if at == stop {
                return Err(runtime(&rt::text(&[
                    &"string (",
                    &shown,
                    &") trailing base64 byte found",
                ])));
            }
            return Err(runtime(&rt::text(&[
                &"string (",
                &shown,
                &") is not valid base64 data",
            ])));
        }
    };
    rt::push_bytes(out, jq_text(&decoded).as_bytes());
    Ok(())
}

/// `@csv` and `@tsv`: one comma- or tab-separated row, from an array of scalars.
pub(crate) fn push_row(out: &mut Bytes, v: &Value, tsv: bool) -> Result<(), Fault> {
    let items: Vec<Value> = match v {
        Value::List(items) => rt::clone_vec(items),
        other => {
            let name: &str = if tsv { "tsv" } else { "csv" };
            return Err(runtime(&rt::text(&[
                &describe(other),
                &" cannot be ",
                &name,
                &"-formatted, only array",
            ])));
        }
    };
    for i in 0..items.len() as u64 {
        if i > 0 {
            rt::push_byte(out, if tsv { 9 } else { 44 });
        }
        push_row_cell(out, &items[i as usize], tsv)?;
    }
    Ok(())
}

pub(crate) fn push_row_cell(out: &mut Bytes, v: &Value, tsv: bool) -> Result<(), Fault> {
    match v {
        Value::Null => Ok(()),
        Value::Bool(value) => {
            rt::push_bytes(out, (if *value { "true" } else { "false" }).as_bytes());
            Ok(())
        }
        Value::Number(value) => {
            if !is_nan_text(&value.text) {
                push_number_text(out, &value.text);
            };
            Ok(())
        }
        Value::Str(value) => {
            if tsv {
                push_tsv_cell(out, value);
                Ok(())
            } else {
                push_csv_cell(out, value);
                Ok(())
            }
        }
        other => Err(runtime(&rt::text(&[
            &describe(other),
            &" is not valid in a csv row",
        ]))),
    }
}

/// A CSV cell: always quoted, with `"` doubled and NUL escaped as `\0`.
pub(crate) fn push_csv_cell(out: &mut Bytes, s: &str) {
    rt::push_byte(out, 34);
    let mut at: u64 = 0;
    let mut i: u64 = 0;
    while i < s.len() as u64 {
        let c = s.as_bytes()[i as usize];
        if c == b'"' || c == 0 {
            if i > at {
                rt::push_bytes(out, (&s[at as usize..i as usize]).as_bytes());
            }
            rt::push_bytes(out, (if c == b'"' { "\"\"" } else { "\\0" }).as_bytes());
            at = i + 1;
        }
        i = i + 1;
    }
    if at < s.len() as u64 {
        rt::push_bytes(out, (&s[at as usize..s.len()]).as_bytes());
    }
    rt::push_byte(out, 34);
}

/// A TSV cell: `\\`, tab, newline, CR, and NUL escaped (matching jq), everything else as written.
pub(crate) fn push_tsv_cell(out: &mut Bytes, s: &str) {
    let mut at: u64 = 0;
    let mut i: u64 = 0;
    while i < s.len() as u64 {
        let c: u8 = s.as_bytes()[i as usize];
        if c == b'\\' || c == b'\t' || c == b'\n' || c == b'\r' || c == 0 {
            if i > at {
                rt::push_bytes(out, (&s[at as usize..i as usize]).as_bytes());
            }
            if c == b'\\' {
                rt::push_bytes(out, "\\\\".as_bytes());
            } else if c == b'\t' {
                rt::push_bytes(out, "\\t".as_bytes());
            } else if c == b'\n' {
                rt::push_bytes(out, "\\n".as_bytes());
            } else if c == b'\r' {
                rt::push_bytes(out, "\\r".as_bytes());
            } else {
                rt::push_bytes(out, "\\0".as_bytes());
            }
            at = i + 1;
        }
        i = i + 1;
    }
    if at < s.len() as u64 {
        rt::push_bytes(out, (&s[at as usize..s.len()]).as_bytes());
    }
}

/// `@sh`: every scalar shell-quoted, an array's elements separated by one space. Inside the
/// quotes a `'` closes, escapes and reopens the quotation, and a NUL byte is spelled as jq
/// spells it: a backslash and a `0`, so no shell word can hold a truncated value.
pub(crate) fn push_sh(out: &mut Bytes, v: &Value) -> Result<(), Fault> {
    match v {
        Value::List(items) => {
            for i in 0..items.len() as u64 {
                if i > 0 {
                    rt::push_byte(out, 32);
                }
                push_sh_one(out, &items[i as usize])?;
            }
            Ok(())
        }
        other => push_sh_one(out, other),
    }
}

pub(crate) fn push_sh_one(out: &mut Bytes, v: &Value) -> Result<(), Fault> {
    match v {
        Value::Null => {
            rt::push_bytes(out, "null".as_bytes());
            Ok(())
        }
        Value::Bool(value) => {
            rt::push_bytes(out, (if *value { "true" } else { "false" }).as_bytes());
            Ok(())
        }
        Value::Number(value) => {
            push_number_text(out, &value.text);
            Ok(())
        }
        Value::Str(value) => {
            rt::push_byte(out, 39);
            let mut at: u64 = 0;
            let mut i: u64 = 0;
            while i < value.len() as u64 {
                let c: u8 = value.as_bytes()[i as usize];
                if c == b'\'' || c == 0 {
                    if i > at {
                        rt::push_bytes(out, (&value[at as usize..i as usize]).as_bytes());
                    }
                    // jq 1.8.2 escapes exactly these two bytes: a quote closes, escapes and
                    // reopens the word, and a NUL becomes a backslash then a `0` (92u8, 48u8)
                    // inside the quotes, never a raw NUL. Every other byte is copied verbatim.
                    if c == b'\'' {
                        rt::push_bytes(out, "'\\''".as_bytes());
                    } else {
                        rt::push_bytes(out, "\\0".as_bytes());
                    }
                    at = i + 1;
                }
                i = i + 1;
            }
            if at < value.len() as u64 {
                rt::push_bytes(out, (&value[at as usize..value.len()]).as_bytes());
            }
            rt::push_byte(out, 39);
            Ok(())
        }
        other => Err(runtime(&rt::text(&[
            &describe(other),
            &" can not be escaped for shell",
        ]))),
    }
}

/// `@html`: `&`, `<`, `>`, `'` and `"` become their entities and NUL becomes `\0`;
/// every other byte is copied.
pub(crate) fn push_html(out: &mut Bytes, s: &str) {
    let mut at: u64 = 0;
    let mut i: u64 = 0;
    while i < s.len() as u64 {
        let c: u8 = s.as_bytes()[i as usize];
        let entity: &str = if c == 38 {
            "&amp;"
        } else if c == 60 {
            "&lt;"
        } else if c == 62 {
            "&gt;"
        } else if c == b'\'' {
            "&apos;"
        } else if c == b'"' {
            "&quot;"
        } else if c == 0 {
            "\\0"
        } else {
            ""
        };
        if !entity.is_empty() {
            if i > at {
                rt::push_bytes(out, (&s[at as usize..i as usize]).as_bytes());
            }
            rt::push_bytes(out, entity.as_bytes());
            at = i + 1;
        }
        i = i + 1;
    }
    if at < s.len() as u64 {
        rt::push_bytes(out, (&s[at as usize..s.len()]).as_bytes());
    }
}
