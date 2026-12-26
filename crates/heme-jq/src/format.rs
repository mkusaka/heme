//! The `@name` formatters.
use crate::eval::{R, fail};
use crate::json;
use crate::value::Value;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = c.iter().fold(0u32, |a, x| a << 8 | u32::from(*x)) << (8 * (3 - c.len()));
        for i in 0..4 {
            out.push(if i <= c.len() {
                char::from(B64[(n >> (18 - 6 * i) & 63) as usize])
            } else {
                '='
            });
        }
    }
    out
}

/// jq's decoder: the first `=` ends the data and padding is optional.
fn decode(s: &str) -> Result<Vec<u8>, &'static str> {
    let data = s.split('=').next().unwrap_or("").as_bytes();
    let mut out = Vec::with_capacity(data.len() / 4 * 3 + 3);
    let (mut acc, mut bits) = (0u32, 0);
    for c in data {
        let Some(v) = B64.iter().position(|b| b == c) else {
            return Err("is not valid base64 data");
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    if data.len() % 4 == 1 {
        return Err("trailing base64 byte found");
    }
    Ok(out)
}

fn row(v: &Value, tsv: bool) -> R<String> {
    let Value::Arr(a) = v else {
        let name = if tsv { "tsv" } else { "csv" };
        let what = v.describe();
        return fail(format!("{what} cannot be {name}-formatted, only array"));
    };
    let mut out = String::new();
    for (i, x) in a.iter().enumerate() {
        if i > 0 {
            out.push(if tsv { '\t' } else { ',' });
        }
        match x {
            Value::Null => {}
            Value::Str(s) if tsv => {
                for c in s.chars() {
                    match c {
                        '\\' => out.push_str("\\\\"),
                        '\t' => out.push_str("\\t"),
                        '\n' => out.push_str("\\n"),
                        '\r' => out.push_str("\\r"),
                        '\0' => out.push_str("\\0"),
                        c => out.push(c),
                    }
                }
            }
            Value::Str(s) => {
                out.push('"');
                out.push_str(&s.replace('"', "\"\""));
                out.push('"');
            }
            x if x.is_container() => {
                return fail(format!("{} is not valid in a csv row", x.describe()));
            }
            x if x.as_f64().is_some_and(f64::is_nan) => {}
            x => out.push_str(&x.to_json()),
        }
    }
    Ok(out)
}

fn shell(v: &Value, out: &mut String) -> R {
    match v {
        Value::Str(s) => {
            out.push('\'');
            out.push_str(&s.replace('\'', "'\\''").replace('\0', "\\0"));
            out.push('\'');
        }
        v if v.is_container() => {
            return fail(format!("{} can not be escaped for shell", v.describe()));
        }
        v => out.push_str(&v.to_json()),
    }
    Ok(())
}

pub fn apply(v: &Value, name: &Value) -> R<Value> {
    let Value::Str(name) = name else {
        return fail(format!("{} is not a valid format", name.describe()));
    };
    Ok(match name.as_str() {
        "text" => Value::Str(v.text()),
        "json" => Value::from(v.to_json()),
        "csv" => Value::from(row(v, false)?),
        "tsv" => Value::from(row(v, true)?),
        "html" => {
            let t = v.text();
            let mut out = String::with_capacity(t.len());
            for c in t.chars() {
                match c {
                    '&' => out.push_str("&amp;"),
                    '<' => out.push_str("&lt;"),
                    '>' => out.push_str("&gt;"),
                    '\'' => out.push_str("&apos;"),
                    '"' => out.push_str("&quot;"),
                    c => out.push(c),
                }
            }
            Value::from(out)
        }
        "uri" => {
            let t = v.text();
            let mut out = String::with_capacity(t.len());
            for b in t.bytes() {
                if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                    out.push(char::from(b));
                } else {
                    out.push_str(&format!("%{b:02X}"));
                }
            }
            Value::from(out)
        }
        "sh" => {
            let mut out = String::new();
            match v {
                Value::Arr(a) => {
                    for (i, x) in a.iter().enumerate() {
                        if i > 0 {
                            out.push(' ');
                        }
                        shell(x, &mut out)?;
                    }
                }
                v => shell(v, &mut out)?,
            }
            Value::from(out)
        }
        "base64" => Value::from(encode(v.text().as_bytes())),
        "base64d" => {
            let t = v.text();
            match decode(&t) {
                Ok(b) => Value::Str(json::lossy(&b)),
                Err(m) => return fail(format!("{} {m}", Value::Str(t).describe())),
            }
        }
        name => return fail(format!("{name} is not a valid format")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips_every_length() {
        for n in 0..20u8 {
            let b: Vec<u8> = (0..n).map(|x| x.wrapping_mul(37)).collect();
            assert_eq!(decode(&encode(&b)).unwrap(), b);
        }
        assert_eq!(decode("aGk").unwrap(), b"hi");
        assert!(decode("a").is_err() && decode("a!").is_err());
    }
}
