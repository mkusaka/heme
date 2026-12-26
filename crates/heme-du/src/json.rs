//! The part of Blood's `std.json` that reads an ncdu export: values one at a time from a position in
//! the text, and strings for JSON output.

/// Why reading stopped: what was expected at byte `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bad {
    pub at: usize,
    pub expected: &'static str,
}

fn is_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

/// A reader of JSON text at a position.
struct Parser<'a> {
    d: &'a [u8],
    at: usize,
}

const VALUE: &str = "a JSON value";
const JSON_DEPTH: usize = 128;

impl Parser<'_> {
    /// Skips whitespace and returns the next byte without consuming it.
    fn peek(&mut self) -> Option<u8> {
        while self.d.get(self.at).is_some_and(|b| is_ws(*b)) {
            self.at += 1;
        }
        self.d.get(self.at).copied()
    }

    /// Whether a scalar may end at `end`.
    fn ends(&self, end: usize) -> bool {
        self.d
            .get(end)
            .is_none_or(|b| is_ws(*b) || matches!(b, b',' | b']' | b'}'))
    }

    fn uint(&mut self, what: &'static str) -> Result<usize, Bad> {
        self.peek();
        let s = &self.d[self.at..];
        let n = s.iter().take_while(|b| b.is_ascii_digit()).count();
        let v = std::str::from_utf8(&s[..n])
            .ok()
            .and_then(|s| s.parse().ok());
        match v {
            Some(v) if (n == 1 || s[0] != b'0') && self.ends(self.at + n) => {
                self.at += n;
                Ok(v)
            }
            _ => Err(Bad {
                expected: what,
                at: self.at,
            }),
        }
    }

    fn word(&mut self, w: &[u8]) -> bool {
        let ok = self.d[self.at..].starts_with(w) && self.ends(self.at + w.len());
        if ok {
            self.at += w.len();
        }
        ok
    }

    fn bool(&mut self) -> Result<bool, Bad> {
        self.peek();
        if self.word(b"true") {
            Ok(true)
        } else if self.word(b"false") {
            Ok(false)
        } else {
            Err(Bad {
                expected: "bool",
                at: self.at,
            })
        }
    }

    fn hex4(&self, at: usize) -> Option<u32> {
        let s = self.d.get(at..at + 4)?;
        let ok = s.iter().all(u8::is_ascii_hexdigit);
        ok.then(|| u32::from_str_radix(std::str::from_utf8(s).ok()?, 16).ok())?
    }

    /// Decodes a string at the current position. Bytes above 0x7F are kept as they are.
    fn string(&mut self) -> Option<Vec<u8>> {
        if self.peek() != Some(b'"') {
            return None;
        }
        let mut i = self.at + 1;
        let mut out = vec![];
        loop {
            let b = *self.d.get(i)?;
            i += 1;
            match b {
                b'"' => break,
                0..0x20 => return None,
                b'\\' => {
                    let c = *self.d.get(i)?;
                    i += 1;
                    out.push(match c {
                        b'"' | b'\\' | b'/' => c,
                        b'n' => b'\n',
                        b'r' => b'\r',
                        b't' => b'\t',
                        b'b' => 8,
                        b'f' => 12,
                        b'u' => {
                            let mut v = self.hex4(i)?;
                            i += 4;
                            if (0xD800..0xDC00).contains(&v)
                                && self.d.get(i..i + 2) == Some(b"\\u")
                                && let Some(lo) = self.hex4(i + 2)
                                && (0xDC00..0xE000).contains(&lo)
                            {
                                v = 0x10000 + ((v - 0xD800) << 10) + (lo - 0xDC00);
                                i += 6;
                            }
                            let ch = char::from_u32(v).unwrap_or('\u{fffd}');
                            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                            continue;
                        }
                        _ => return None,
                    });
                }
                _ => out.push(b),
            }
        }
        self.at = i;
        Some(out)
    }

    /// A string that must be valid UTF-8, such as an object key.
    fn text(&mut self) -> Result<Vec<u8>, Bad> {
        self.peek();
        let at = self.at;
        self.string()
            .filter(|s| std::str::from_utf8(s).is_ok())
            .ok_or(Bad {
                expected: "str",
                at,
            })
    }

    fn number(&mut self) -> bool {
        let digits = |p: &Self, i: usize| {
            p.d[i.min(p.d.len())..]
                .iter()
                .take_while(|b| b.is_ascii_digit())
                .count()
        };
        let mut i = self.at + (self.d[self.at] == b'-') as usize;
        let n = digits(self, i);
        if n == 0 || (n > 1 && self.d[i] == b'0') {
            return false;
        }
        i += n;
        if self.d.get(i) == Some(&b'.') {
            let n = digits(self, i + 1);
            if n == 0 {
                return false;
            }
            i += 1 + n;
        }
        if matches!(self.d.get(i), Some(b'e' | b'E')) {
            i += 1 + matches!(self.d.get(i + 1), Some(b'+' | b'-')) as usize;
            let n = digits(self, i);
            if n == 0 {
                return false;
            }
            i += n;
        }
        let ok = self.ends(i);
        if ok {
            self.at = i;
        }
        ok
    }

    /// Skips one value of any type.
    fn skip(&mut self) -> Result<(), Bad> {
        let mut open: Vec<u8> = vec![];
        loop {
            let Some(b) = self.peek() else {
                return Err(Bad {
                    expected: VALUE,
                    at: self.at,
                });
            };
            let start = self.at;
            if b == b'[' || b == b'{' {
                if open.len() >= JSON_DEPTH {
                    return Err(Bad {
                        expected: "at most 128 levels of nesting",
                        at: start,
                    });
                }
                self.at += 1;
                open.push(b + 2);
                if self.peek() == Some(b + 2) {
                    self.at += 1;
                    open.pop();
                } else {
                    if b == b'{' {
                        self.key()?;
                    }
                    continue;
                }
            } else {
                let ok = match b {
                    b'"' => self.text().is_ok(),
                    b'-' | b'0'..=b'9' => self.number(),
                    _ => self.word(b"true") || self.word(b"false") || self.word(b"null"),
                };
                if !ok {
                    return Err(Bad {
                        expected: VALUE,
                        at: start,
                    });
                }
            }
            // A value just ended: close containers until another value is due.
            loop {
                let Some(&close) = open.last() else {
                    return Ok(());
                };
                match self.peek() {
                    Some(b',') => {
                        self.at += 1;
                        if close == b'}' {
                            self.key()?;
                        }
                        break;
                    }
                    Some(c) if c == close => {
                        self.at += 1;
                        open.pop();
                    }
                    _ if close == b'}' => {
                        return Err(Bad {
                            expected: "`,` or `}`",
                            at: self.at,
                        });
                    }
                    _ => {
                        return Err(Bad {
                            expected: "`,` or `]`",
                            at: self.at,
                        });
                    }
                }
            }
        }
    }

    fn key(&mut self) -> Result<(), Bad> {
        self.peek();
        let at = self.at;
        self.text().map_err(|_| Bad {
            expected: "str",
            at,
        })?;
        if self.peek() != Some(b':') {
            return Err(Bad {
                expected: "`:`",
                at: self.at,
            });
        }
        self.at += 1;
        Ok(())
    }
}

/// Runs `read` on the text from `at` on, and moves `at` to where it stopped.
fn from<T>(
    d: &[u8],
    at: &mut usize,
    read: impl FnOnce(&mut Parser) -> Result<T, Bad>,
) -> Result<T, Bad> {
    let mut p = Parser { d, at: *at };
    let got = read(&mut p);
    *at = p.at;
    got
}
pub fn skip_ws(d: &[u8], at: usize) -> usize {
    let mut p = Parser { d, at };
    p.peek();
    p.at
}
/// Skips one value of any type.
pub fn skip_value(d: &[u8], at: &mut usize) -> Result<(), Bad> {
    from(d, at, |p| p.skip())
}
pub fn get_u64(d: &[u8], at: &mut usize) -> Result<usize, Bad> {
    from(d, at, |p| p.uint("u64"))
}
pub fn get_i64(d: &[u8], at: &mut usize) -> Result<i64, Bad> {
    from(d, at, |p| {
        let negative = p.peek() == Some(b'-');
        let start = p.at;
        p.at += usize::from(negative);
        let bad = Bad {
            expected: "i64",
            at: start,
        };
        let digit = p.d.get(p.at).is_some_and(u8::is_ascii_digit);
        let v = p.uint("i64").ok().filter(|_| digit).ok_or(bad)?;
        let v = if negative { -(v as i128) } else { v as i128 };
        i64::try_from(v).map_err(|_| bad)
    })
}
pub fn get_bool(d: &[u8], at: &mut usize) -> Result<bool, Bad> {
    from(d, at, |p| p.bool())
}
/// A string of UTF-8.
pub fn get_str(d: &[u8], at: &mut usize) -> Result<String, Bad> {
    from(d, at, |p| {
        let start = {
            p.peek();
            p.at
        };
        String::from_utf8(p.text()?).map_err(|_| Bad {
            expected: "str",
            at: start,
        })
    })
}
/// A string of any bytes.
pub fn get_str_bytes(d: &[u8], at: &mut usize) -> Result<Vec<u8>, Bad> {
    from(d, at, |p| {
        p.peek();
        let start = p.at;
        p.string().ok_or(Bad {
            expected: "str",
            at: start,
        })
    })
}

/// Appends UTF-8 as a JSON string.
pub fn push_str_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.push(b'"');
    let mut from = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if b >= 0x20 && b != b'"' && b != b'\\' {
            continue;
        }
        out.extend_from_slice(&bytes[from..i]);
        from = i + 1;
        let short = match b {
            b'"' | b'\\' => b,
            b'\n' => b'n',
            b'\r' => b'r',
            b'\t' => b't',
            8 => b'b',
            12 => b'f',
            _ => {
                out.extend_from_slice(b"\\u00");
                out.extend_from_slice(&[b'0' | b >> 4, crate::hex_digit_lower(b)]);
                continue;
            }
        };
        out.extend_from_slice(&[b'\\', short]);
    }
    out.extend_from_slice(&bytes[from..]);
    out.push(b'"');
}
