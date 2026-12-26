//! JSON input. `parse_doc` is the strict fast path; whatever it declines goes to `Reader`, the
//! incremental tokenizer that defines the loose syntax, the event streams, and every message.
use crate::ast::Want;
use crate::jstr::JStr;
use crate::num;
use crate::value::{Obj, Value};
use crate::write::{find_special, scan_plain};
use std::rc::Rc;

/// Parser stack slots: an array takes one, an object with a pending key takes two.
pub const MAX_SLOTS: usize = 10_000;
pub const MAX_TREE: usize = 65_536;

pub enum Decline {
    /// The document continues past the buffer.
    More,
    /// Not strict JSON; the reader decides what it means.
    Loose,
}

/// Recently seen member names, so records of one shape share their keys.
pub struct Keys(Vec<Option<JStr>>);

impl Keys {
    pub fn new() -> Keys {
        Keys(vec![None; 256])
    }
    fn get(&mut self, s: &str) -> JStr {
        let b = s.as_bytes();
        if b.len() > 40 {
            return JStr::new(s);
        }
        let mut h = b.len() as u32;
        if let (Some(a), Some(z)) = (b.first(), b.last()) {
            let m = b[b.len() / 2];
            h = h * 31 + u32::from(*a);
            h = h * 31 + u32::from(m);
            h = h * 31 + u32::from(*z);
        }
        let slot = &mut self.0[(h ^ (h >> 8)) as usize & 255];
        match slot {
            Some(k) if k.as_str() == s => k.clone(),
            _ => slot.insert(JStr::new(s)).clone(),
        }
    }
}

impl Default for Keys {
    fn default() -> Self {
        Self::new()
    }
}

pub fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

/// The letter of an escape that the writer spells the same way.
pub fn is_short(c: u8) -> bool {
    matches!(c, b'"' | b'\\' | b'b' | b'f' | b'n' | b'r' | b't')
}

struct Fast<'a> {
    b: &'a [u8],
    i: usize,
    eof: bool,
    keys: &'a mut Keys,
}

type F<T> = Result<T, Decline>;

impl Fast<'_> {
    fn end<T>(&self) -> F<T> {
        Err(if self.eof {
            Decline::Loose
        } else {
            Decline::More
        })
    }

    #[inline]
    fn ws(&mut self) -> F<u8> {
        loop {
            match self.b.get(self.i) {
                Some(c) if is_ws(*c) => self.i += 1,
                Some(c) => return Ok(*c),
                None => return self.end(),
            }
        }
    }

    fn word(&mut self, w: &[u8], v: Value, top: bool) -> F<Value> {
        let rest = &self.b[self.i..];
        if rest.len() < w.len() {
            return if w.starts_with(rest) {
                self.end()
            } else {
                Err(Decline::Loose)
            };
        }
        if !rest.starts_with(w) {
            return Err(Decline::Loose);
        }
        self.i += w.len();
        self.scalar_end(top)?;
        Ok(v)
    }

    fn scalar_end(&self, top: bool) -> F<()> {
        match self.b.get(self.i) {
            Some(c) if is_ws(*c) => Ok(()),
            Some(b',' | b']' | b'}') if !top => Ok(()),
            Some(b'[' | b'{' | b'"') if top => Ok(()),
            Some(_) => Err(Decline::Loose),
            None if self.eof && top => Ok(()),
            None => self.end(),
        }
    }

    /// Checks a number and steps past it; true when it is digits with an optional sign.
    fn digits(&mut self, top: bool) -> F<bool> {
        let start = self.i;
        let b = self.b;
        let run = |mut i: usize| {
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            i
        };
        let first = start + usize::from(b[start] == b'-');
        let mut i = run(first);
        let mut from = first;
        let mut plain = true;
        if i - first > 1 && b[first] == b'0' {
            return Err(Decline::Loose);
        }
        if i > first && b.get(i) == Some(&b'.') {
            plain = false;
            from = i + 1;
            i = run(from);
        }
        if i > from && matches!(b.get(i), Some(b'e' | b'E')) {
            plain = false;
            from = i + 1 + usize::from(matches!(b.get(i + 1), Some(b'+' | b'-')));
            i = run(from);
        }
        if i <= from {
            return if i >= b.len() {
                self.end()
            } else {
                Err(Decline::Loose)
            };
        }
        self.i = i;
        self.scalar_end(top)?;
        Ok(plain)
    }

    fn number(&mut self, top: bool) -> F<Value> {
        let start = self.i;
        let plain = self.digits(top)?;
        let text = &self.b[start..self.i];
        if let Some(v) = num::canon_int(text).filter(|_| plain) {
            return Ok(Value::Int(v));
        }
        // Digits, signs, a point, and an exponent mark are ASCII.
        let text = std::str::from_utf8(text).map_err(|_| Decline::Loose)?;
        Ok(Value::literal(text))
    }

    /// The string whose opening quote is at the cursor.
    #[inline]
    fn string<T>(&mut self, make: impl FnOnce(&mut Keys, &str) -> T) -> F<T> {
        let start = self.i + 1;
        let (n, ascii) = scan_plain(&self.b[start..]);
        if ascii && self.b.get(start + n) == Some(&b'"') {
            self.i = start + n + 1;
            // SAFETY: `scan_plain` found only bytes below 128 in this range, which are UTF-8.
            let s = unsafe { std::str::from_utf8_unchecked(&self.b[start..start + n]) };
            return Ok(make(self.keys, s));
        }
        self.odd_string(start, start + n, make)
    }

    /// A string with an escape, a DEL, or a character that is not ASCII at or after `i`.
    #[inline(never)]
    fn odd_string<T>(
        &mut self,
        start: usize,
        mut i: usize,
        make: impl FnOnce(&mut Keys, &str) -> T,
    ) -> F<T> {
        loop {
            match self.b.get(i) {
                None => return self.end(),
                Some(b'"') => break,
                Some(127) => i += 1,
                Some(b'\\') => return self.escaped(start, i, make),
                Some(_) => return Err(Decline::Loose),
            }
            i += find_special(&self.b[i..]);
        }
        self.i = i + 1;
        match std::str::from_utf8(&self.b[start..i]) {
            Ok(s) => Ok(make(self.keys, s)),
            Err(_) => Err(Decline::Loose),
        }
    }

    /// `string` without its text.
    fn skip_string(&mut self) -> F<()> {
        let start = self.i + 1;
        let (n, ascii) = scan_plain(&self.b[start..]);
        if ascii && self.b.get(start + n) == Some(&b'"') {
            self.i = start + n + 1;
            return Ok(());
        }
        let mut i = start + n;
        loop {
            match self.b.get(i) {
                Some(b'"') => break,
                Some(b'\\') if self.b.get(i + 1).is_some_and(|c| is_short(*c)) => i += 2,
                Some(127) => i += 1,
                _ => return self.odd_string(start, i, |_, _| ()),
            }
            i += find_special(&self.b[i..]);
        }
        self.i = i + 1;
        std::str::from_utf8(&self.b[start..i]).map_err(|_| Decline::Loose)?;
        Ok(())
    }

    fn escaped<T>(
        &mut self,
        start: usize,
        at: usize,
        make: impl FnOnce(&mut Keys, &str) -> T,
    ) -> F<T> {
        let mut i = at;
        loop {
            match self.b.get(i) {
                None => return self.end(),
                Some(b'"') => break,
                Some(b'\\') => i += 2,
                Some(c) if *c < 32 => return Err(Decline::Loose),
                Some(_) => {
                    i += 1;
                    i += self.b.get(i..).map_or(0, find_special);
                }
            }
        }
        self.i = i + 1;
        let raw = unescape(&self.b[start..i]).map_err(|_| Decline::Loose)?;
        match std::str::from_utf8(&raw) {
            Ok(s) => Ok(make(self.keys, s)),
            Err(_) => Err(Decline::Loose),
        }
    }

    /// Checks the value at the cursor without building it.
    fn skip(&mut self, held: usize) -> F<()> {
        let top = held == 0;
        let open = self.ws()?;
        match open {
            b'"' => return self.skip_string(),
            b'{' | b'[' => {}
            b'-' | b'0'..=b'9' => return self.digits(top).map(|_| ()),
            b't' => return self.word(b"true", Value::Null, top).map(|_| ()),
            b'f' => return self.word(b"false", Value::Null, top).map(|_| ()),
            b'n' => return self.word(b"null", Value::Null, top).map(|_| ()),
            _ => return Err(Decline::Loose),
        }
        if held >= MAX_SLOTS {
            return Err(Decline::Loose);
        }
        let object = open == b'{';
        let close = open + 2;
        self.i += 1;
        if self.ws()? == close {
            self.i += 1;
            return Ok(());
        }
        loop {
            if object {
                if self.ws()? != b'"' {
                    return Err(Decline::Loose);
                }
                self.skip_string()?;
                if self.ws()? != b':' {
                    return Err(Decline::Loose);
                }
                self.i += 1;
            }
            self.skip(held + 1 + usize::from(object))?;
            let c = self.ws()?;
            self.i += 1;
            if c == close {
                return Ok(());
            }
            if c != b',' {
                return Err(Decline::Loose);
            }
        }
    }

    /// A value with only the wanted members of its objects; the others are checked and dropped.
    fn part(&mut self, held: usize, want: &Want) -> F<Value> {
        if want.all || self.ws()? != b'{' || held >= MAX_SLOTS {
            return self.value(held);
        }
        self.i += 1;
        let mut items = Vec::with_capacity(want.members.len());
        if self.ws()? == b'}' {
            self.i += 1;
            return Ok(Value::obj(Obj::new()));
        }
        loop {
            if self.ws()? != b'"' {
                return Err(Decline::Loose);
            }
            let k = self.string(|_, k| want.members.iter().find(|w| w.0.as_str() == k))?;
            if self.ws()? != b':' {
                return Err(Decline::Loose);
            }
            self.i += 1;
            match k {
                Some((k, w)) => items.push((k.clone(), self.part(held + 2, w)?)),
                None => self.skip(held + 2)?,
            }
            let c = self.ws()?;
            self.i += 1;
            match c {
                b',' => {}
                b'}' => return Ok(Value::obj(Obj::from_decoded(items))),
                _ => return Err(Decline::Loose),
            }
        }
    }

    fn value(&mut self, held: usize) -> F<Value> {
        let top = held == 0;
        match self.ws()? {
            b'"' => self.string(|_, s| Value::Str(JStr::new(s))),
            b'{' => {
                if held >= MAX_SLOTS {
                    return Err(Decline::Loose);
                }
                self.i += 1;
                if self.ws()? == b'}' {
                    self.i += 1;
                    return Ok(Value::obj(Obj::new()));
                }
                let mut items = Vec::with_capacity(4);
                loop {
                    if self.ws()? != b'"' {
                        return Err(Decline::Loose);
                    }
                    let k = self.string(Keys::get)?;
                    if self.ws()? != b':' {
                        return Err(Decline::Loose);
                    }
                    self.i += 1;
                    let v = self.value(held + 2)?;
                    items.push((k, v));
                    let c = self.ws()?;
                    self.i += 1;
                    match c {
                        b',' => {}
                        b'}' => return Ok(Value::obj(Obj::from_decoded(items))),
                        _ => return Err(Decline::Loose),
                    }
                }
            }
            b'[' => {
                if held >= MAX_SLOTS {
                    return Err(Decline::Loose);
                }
                self.i += 1;
                if self.ws()? == b']' {
                    self.i += 1;
                    return Ok(Value::arr(vec![]));
                }
                let mut items = Vec::with_capacity(4);
                loop {
                    items.push(self.value(held + 1)?);
                    let c = self.ws()?;
                    self.i += 1;
                    match c {
                        b',' => {}
                        b']' => return Ok(Value::arr(items)),
                        _ => return Err(Decline::Loose),
                    }
                }
            }
            b'-' | b'0'..=b'9' => self.number(top),
            b't' => self.word(b"true", Value::Bool(true), top),
            b'f' => self.word(b"false", Value::Bool(false), top),
            b'n' => self.word(b"null", Value::Null, top),
            _ => Err(Decline::Loose),
        }
    }
}

/// Parses the document at the start of `b`. `eof` says that nothing follows the buffer.
pub fn parse_doc(b: &[u8], eof: bool, keys: &mut Keys) -> Result<(Value, usize), Decline> {
    let mut p = Fast { b, i: 0, eof, keys };
    let v = p.value(0)?;
    Ok((v, p.i))
}

/// Parses the element at the start of `b`, which a comma or bracket has to follow.
pub fn parse_element(b: &[u8], eof: bool, keys: &mut Keys) -> Result<(Value, usize), Decline> {
    let mut p = Fast { b, i: 0, eof, keys };
    let v = p.value(1)?;
    Ok((v, p.i))
}

/// `parse_doc` for a query that reads only the parts in `want`.
pub fn parse_part(
    b: &[u8],
    eof: bool,
    keys: &mut Keys,
    want: &Want,
) -> Result<(Value, usize), Decline> {
    let mut p = Fast { b, i: 0, eof, keys };
    let v = p.part(0, want)?;
    Ok((v, p.i))
}

fn hex4(b: &[u8]) -> Option<u32> {
    b.get(..4)?
        .iter()
        .try_fold(0, |a, c| Some(a * 16 + char::from(*c).to_digit(16)?))
}

pub fn is_high_surrogate(cp: u32) -> bool {
    (0xd800..0xdc00).contains(&cp)
}
pub fn is_low_surrogate(cp: u32) -> bool {
    (0xdc00..0xe000).contains(&cp)
}

/// The character that `hi` makes with the `\uXXXX` escape at the start of `b`.
pub fn decode_surrogate_pair(hi: u32, b: &[u8]) -> Option<u32> {
    let lo = b.strip_prefix(b"\\u").and_then(hex4)?;
    is_low_surrogate(lo).then(|| 0x10000 + ((hi - 0xd800) << 10) + (lo - 0xdc00))
}

pub const PAIR_ERROR: &str = "Invalid \\uXXXX\\uXXXX surrogate pair escape";

/// Decodes the escape after a backslash at `b[0]`, returning the bytes read.
pub fn escape(b: &[u8], out: &mut Vec<u8>) -> Result<usize, &'static str> {
    let c = match b.first() {
        Some(b'"') => b'"',
        Some(b'\\') => b'\\',
        Some(b'/') => b'/',
        Some(b'b') => 8,
        Some(b'f') => 12,
        Some(b'n') => 10,
        Some(b'r') => 13,
        Some(b't') => 9,
        Some(b'u') => {
            if b.len() < 5 {
                return Err("Invalid \\uXXXX escape");
            }
            let hi = hex4(&b[1..]).ok_or("Invalid characters in \\uXXXX escape")?;
            let (cp, used) = if is_high_surrogate(hi) {
                (decode_surrogate_pair(hi, &b[5..]).ok_or(PAIR_ERROR)?, 11)
            } else if is_low_surrogate(hi) {
                (0xfffd, 5)
            } else {
                (hi, 5)
            };
            let ch = char::from_u32(cp).unwrap_or('\u{fffd}');
            out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
            return Ok(used);
        }
        _ => return Err("Invalid escape"),
    };
    out.push(c);
    Ok(1)
}

/// The bytes between two quotes with escapes resolved, or the first problem from the left.
fn unescape(b: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            0..32 => {
                return Err(
                    "Invalid string: control characters from U+0000 through U+001F must be escaped",
                );
            }
            b'\\' => i += 1 + escape(&b[i + 1..], &mut out)?,
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    Ok(out)
}

/// One UTF-8 sequence the way jq reads it: the lead byte promises a length, and an ill-formed
/// run becomes a single U+FFFD.
fn utf8_run(d: &[u8]) -> (usize, bool) {
    let want = match d[0] {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return (1, false),
    };
    if want > d.len() {
        return (d.len(), false);
    }
    let got = 1 + d[1..want].iter().take_while(|c| **c & 0xc0 == 0x80).count();
    if got < want {
        return (got, false);
    }
    (want, std::str::from_utf8(&d[..want]).is_ok())
}

pub fn lossy(d: &[u8]) -> JStr {
    if let Ok(s) = std::str::from_utf8(d) {
        return JStr::new(s);
    }
    let mut out = Vec::with_capacity(d.len() + 8);
    let mut i = 0;
    while i < d.len() {
        if d[i] < 128 {
            out.push(d[i]);
            i += 1;
            continue;
        }
        let (n, ok) = utf8_run(&d[i..]);
        out.extend_from_slice(if ok {
            &d[i..i + n]
        } else {
            "\u{fffd}".as_bytes()
        });
        i += n;
    }
    JStr::new(&String::from_utf8_lossy(&out))
}

/// A number as jq's tokenizer accepts it: signs, `nan`, `infinity`, and missing digits.
pub fn loose_number(t: &str) -> Option<Value> {
    let (sign, body) = match t.as_bytes().first()? {
        b'+' => (b'+', &t[1..]),
        b'-' => (b'-', &t[1..]),
        _ => (0, t),
    };
    let lower = body.to_ascii_lowercase();
    let nan = lower.strip_prefix('s').unwrap_or(&lower);
    if nan
        .strip_prefix("nan")
        .is_some_and(|z| z.bytes().all(|c| c == b'0'))
    {
        return Some(Value::Num(f64::NAN));
    }
    if lower == "inf" || lower == "infinity" {
        let x = f64::INFINITY;
        return Some(Value::Num(if sign == b'-' { -x } else { x }));
    }
    if matches!(body.as_bytes().first()?, b'+' | b'-') {
        return None;
    }
    let (norm, used) = number_text(body.as_bytes())?;
    if used != body.len() {
        return None;
    }
    Some(Value::literal(&if sign == b'-' {
        format!("-{norm}")
    } else {
        norm
    }))
}

/// Reads an unsigned number and spells it as strict JSON (`.5` -> `0.5`, `01.` -> `1`).
pub fn number_text(b: &[u8]) -> Option<(String, usize)> {
    let run = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let int_end = run(0);
    let mut i = int_end;
    if int_end == 0 && !(b.first() == Some(&b'.') && b.get(1).is_some_and(u8::is_ascii_digit)) {
        return None;
    }
    let mut frac = 0..0;
    if b.get(i) == Some(&b'.') {
        frac = i + 1..run(i + 1);
        i = frac.end;
    }
    let exp = i;
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let d = i + 1 + usize::from(matches!(b.get(i + 1), Some(b'+' | b'-')));
        let e = run(d);
        if e > d {
            i = e;
        }
    }
    let ascii = |r: &[u8]| String::from_utf8_lossy(r).into_owned();
    let int = ascii(&b[..int_end]);
    let sig = int.trim_start_matches('0');
    let mut out = String::from(if sig.is_empty() { "0" } else { sig });
    if !frac.is_empty() {
        out.push('.');
        out.push_str(&ascii(&b[frac]));
    }
    out.push_str(&ascii(&b[exp..i]));
    Some((out, i))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Values,
    Events,
    Errors,
}

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Normal,
    Bare,
    Str,
    Escaped,
    /// `--seq`: before the first record separator.
    Seek,
    Resync,
    SkipLine,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Empty,
    AfterComma,
    Child,
}

enum Slot {
    Index(usize),
    Key,
    Field(JStr),
}

struct Level {
    slots: usize,
    slot: Slot,
    phase: Phase,
    keys: Vec<JStr>,
    vals: Vec<Value>,
}

pub struct Reader {
    pub mode: Mode,
    pub seq: bool,
    /// Containers open around the text, which the caller handles.
    pub around: usize,
    pub line: usize,
    pub col: usize,
    pub state: State,
    token: Vec<u8>,
    levels: Vec<Level>,
    pending: Option<Value>,
    pub ready: Vec<Value>,
    last_ws: bool,
    pub ended: bool,
    pub abandoned: bool,
}

type P<T> = Result<T, String>;

pub fn pair(path: Value, v: Value) -> Value {
    Value::arr(vec![path, v])
}

fn atom(d: &[u8], eof: bool) -> P<Value> {
    if let Some(v) = num::canon_int(d) {
        return Ok(Value::Int(v));
    }
    let text = String::from_utf8_lossy(d);
    match &*text {
        "true" => return Ok(Value::Bool(true)),
        "false" => return Ok(Value::Bool(false)),
        "null" => return Ok(Value::Null),
        _ => {}
    }
    loose_number(before_nul(&text)).ok_or_else(|| {
        let lit = text.starts_with(['t', 'f']) || text.starts_with("nu");
        let msg = if lit {
            "Invalid literal"
        } else {
            "Invalid numeric literal"
        };
        format!("{msg}{}", if eof { " at EOF" } else { "" })
    })
}

/// Whether a byte ends a word outside strings.
fn ends_bare(c: u8) -> bool {
    is_ws(c) || matches!(c, b'[' | b']' | b'{' | b'}' | b':' | b',' | b'"')
}

pub fn before_nul(s: &str) -> &str {
    s.split('\0').next().unwrap_or("")
}

impl Reader {
    pub fn new(mode: Mode, seq: bool) -> Reader {
        Reader {
            mode,
            seq,
            around: 0,
            line: 1,
            col: 0,
            state: if seq { State::Seek } else { State::Normal },
            token: vec![],
            levels: vec![],
            pending: None,
            ready: vec![],
            last_ws: false,
            ended: false,
            abandoned: false,
        }
    }

    /// Between top-level values, with nothing buffered.
    pub fn is_idle(&self) -> bool {
        self.state == State::Normal
            && self.levels.is_empty()
            && self.pending.is_none()
            && self.ready.is_empty()
            && !self.ended
    }

    pub fn reset(&mut self, state: State) {
        self.state = state;
        self.last_ws = false;
        self.token.clear();
        self.levels.clear();
        self.pending = None;
        self.ready.clear();
    }

    /// Accounts for bytes that the fast path consumed.
    pub fn advance(&mut self, d: &[u8]) {
        match memchr::memrchr(b'\n', d) {
            Some(p) => {
                self.line += memchr::memchr_iter(b'\n', d).count();
                self.col = d.len() - p - 1;
            }
            None => self.col += d.len(),
        }
        self.last_ws = d.last().is_some_and(|c| is_ws(*c));
    }

    fn err<T>(&self, msg: &str) -> P<T> {
        Err(self.at(msg))
    }

    pub fn path(&self) -> Value {
        let it = self.levels.iter().map(|l| match &l.slot {
            Slot::Index(i) => Value::Num(*i as f64),
            Slot::Key => Value::Null,
            Slot::Field(k) => Value::Str(k.clone()),
        });
        Value::arr(it.collect())
    }

    fn scalar(&mut self, v: Value, eof: bool) -> P<()> {
        let child = self.levels.last().map(|l| l.phase == Phase::Child);
        if self.pending.is_some() || child == Some(true) {
            let at = if eof { " at EOF" } else { "" };
            return self.err(&format!("Expected separator between values{at}"));
        }
        if child.is_some() {
            self.pending = Some(v);
        } else if self.mode == Mode::Values {
            self.ready.push(v);
        } else {
            let p = self.path();
            self.ready.push(pair(p, v));
        }
        Ok(())
    }

    fn field(&mut self) -> P<()> {
        let values = self.mode == Mode::Values;
        match self.levels.last() {
            None if values => return self.err("Expected string key before ':'"),
            None => return self.err("':' not as part of an object"),
            Some(l) => {
                if values {
                    if self.pending.is_none() && l.phase != Phase::Child {
                        return self.err("Expected string key before ':'");
                    }
                    if !matches!(l.slot, Slot::Key) {
                        return self.err("':' not as part of an object");
                    }
                } else if matches!(l.slot, Slot::Index(_)) {
                    return self.err("':' not as part of an object");
                }
            }
        }
        match self.pending.take() {
            None => self.err("Expected string key before ':'"),
            Some(Value::Str(k)) => {
                if let Some(l) = self.levels.last_mut() {
                    l.slot = Slot::Field(k);
                }
                Ok(())
            }
            Some(_) => self.err("Object keys must be strings"),
        }
    }

    fn attach(l: &mut Level, v: Value) {
        if let Slot::Field(k) = &l.slot {
            l.keys.push(k.clone());
        }
        l.vals.push(v);
    }

    fn complete(&mut self) -> P<()> {
        let Some(l) = self.levels.last_mut() else {
            return Ok(());
        };
        if l.phase == Phase::Child {
            return Ok(());
        }
        let Some(v) = self.pending.take() else {
            return self.err("Expected value before ','");
        };
        if matches!(l.slot, Slot::Key) {
            return self.err("Objects must consist of key:value pairs");
        }
        if self.mode == Mode::Values {
            Self::attach(l, v);
        } else {
            let p = self.path();
            self.ready.push(pair(p, v));
        }
        Ok(())
    }

    fn comma(&mut self) -> P<()> {
        if self.levels.is_empty() {
            return self.err("Expected value before ','");
        }
        self.complete()?;
        if let Some(l) = self.levels.last_mut() {
            l.slot = match l.slot {
                Slot::Index(i) => Slot::Index(i + 1),
                _ => Slot::Key,
            };
            l.phase = Phase::AfterComma;
        }
        Ok(())
    }

    fn close(&mut self, array: bool) -> P<()> {
        let values = self.mode == Mode::Values;
        let shape = if array {
            "Unmatched ']'"
        } else {
            "Unmatched '}'"
        };
        let none = self.pending.is_none();
        let Some(l) = self.levels.last() else {
            let at = if values { "" } else { " at the top-level" };
            return self.err(&format!("{shape}{at}"));
        };
        let phase = l.phase;
        let is_index = matches!(l.slot, Slot::Index(_));
        let is_field = matches!(l.slot, Slot::Field(_));
        if values && array != is_index {
            if !array && (!none || phase == Phase::Child) {
                return self.err("Objects must consist of key:value pairs");
            }
            return self.err(shape);
        }
        if none && phase == Phase::AfterComma && !is_field {
            return self.err(match (array, values) {
                (true, _) => "Expected another array element",
                (false, true) => "Expected another key-value pair",
                (false, false) => "Expected another key:value pair",
            });
        }
        if array != is_index {
            return self.err(if array {
                "Unmatched ']' in the middle of an object"
            } else {
                "Unmatched '}' in the middle of an array"
            });
        }
        if none && phase != Phase::Child && is_field {
            return self.err(if values {
                shape
            } else {
                "Missing value in key:value pair"
            });
        }
        let empty = none && phase == Phase::Empty;
        if !empty {
            self.complete()?;
            if !values {
                // The event of the last member has just named the same path.
                let p = match self.ready.last() {
                    Some(Value::Arr(event)) if !none => event[0].clone(),
                    _ => self.path(),
                };
                self.ready.push(Value::arr(vec![p]));
            }
        }
        let Some(level) = self.levels.pop() else {
            return Ok(());
        };
        let key = self
            .levels
            .last()
            .is_some_and(|l| matches!(l.slot, Slot::Key));
        if let Some(l) = self.levels.last_mut().filter(|_| !key) {
            l.phase = Phase::Child;
        }
        if empty || values {
            let v = if array {
                Value::arr(level.vals)
            } else {
                Value::obj(Obj::from_decoded(
                    level.keys.into_iter().zip(level.vals).collect(),
                ))
            };
            if !values {
                let p = self.path();
                self.ready.push(pair(p, v));
            } else if key {
                self.pending = Some(v);
            } else if let Some(l) = self.levels.last_mut() {
                Self::attach(l, v);
            } else {
                self.ready.push(v);
            }
        }
        if self.ready.len() == 2 {
            self.ready.swap(0, 1);
        }
        Ok(())
    }

    fn open(&mut self, array: bool) -> P<()> {
        let values = self.mode == Mode::Values;
        let n = self.levels.len();
        let held = self.levels.last().map_or(self.around, |l| {
            l.slots + usize::from(matches!(l.slot, Slot::Field(_)))
        });
        if values && held >= MAX_SLOTS {
            return self.err("Exceeds depth limit for parsing");
        }
        if !values && n >= MAX_TREE {
            return self.err("nesting depth limit exceeded");
        }
        let last = self.levels.last();
        if self.pending.is_some() || last.is_some_and(|l| l.phase == Phase::Child) {
            return self.err(if values {
                "Expected separator between values"
            } else {
                "Expected a separator between values"
            });
        }
        if let Some(l) = last.filter(|l| !values && matches!(l.slot, Slot::Key)) {
            let after = if l.phase == Phase::Empty {
                "'{'"
            } else {
                "',' in object"
            };
            let found = if array { '[' } else { '{' };
            return self.err(&format!("Expected string key after {after}, not '{found}'"));
        }
        self.levels.push(Level {
            slots: held + 1,
            slot: if array { Slot::Index(0) } else { Slot::Key },
            phase: Phase::Empty,
            keys: vec![],
            vals: vec![],
        });
        Ok(())
    }

    fn finish_atom(&mut self, eof: bool) -> P<()> {
        let v = match atom(&self.token, eof) {
            Ok(v) => v,
            Err(m) => return self.err(&m),
        };
        let top = self.levels.is_empty();
        if self.seq && self.mode == Mode::Values && eof && v.is_num() && top {
            return self.err("Potentially truncated top-level numeric value at EOF");
        }
        self.token.clear();
        self.state = State::Normal;
        self.scalar(v, eof)
    }

    fn separator(&mut self, prev_ws: bool) -> P<()> {
        let in_str = matches!(self.state, State::Str | State::Escaped);
        if self.mode != Mode::Values {
            if !self.levels.is_empty() {
                return self.err("Truncated value");
            }
            if self.state == State::Bare {
                return self.finish_atom(false);
            }
            if in_str && (self.state == State::Escaped || self.token.len() > 1) {
                let msg = atom(&self.token[1..], false).err();
                return self.err(&msg.unwrap_or_else(|| "Truncated value".into()));
            }
            self.reset(State::Normal);
            return Ok(());
        }
        if in_str {
            if self.state == State::Escaped || self.token.len() > 1 {
                return self.err("Truncated value");
            }
        } else if !prev_ws && !self.levels.is_empty() {
            return self.err("Truncated value");
        } else if self.state == State::Bare {
            let num = atom(&self.token, false).is_ok_and(|v| v.is_num());
            return self.err(if num {
                "Potentially truncated top-level numeric value"
            } else {
                "Truncated value"
            });
        }
        self.reset(State::Normal);
        Ok(())
    }

    fn byte(&mut self, c: u8) -> P<()> {
        if self.state == State::SkipLine {
            if c == b'\n' {
                self.state = State::Normal;
            }
            return Ok(());
        }
        if c == b'\n' {
            self.line += 1;
            self.col = 0;
        } else {
            self.col += 1;
        }
        let prev_ws = self.last_ws;
        if self.seq && c == 30 {
            return self.separator(prev_ws);
        }
        match self.state {
            State::Seek | State::Resync => return Ok(()),
            State::Str | State::Escaped => {
                self.last_ws = false;
                self.token.push(c);
                if self.state == State::Escaped {
                    self.state = State::Str;
                } else if c == b'\\' {
                    self.state = State::Escaped;
                } else if c == b'"' {
                    let body = &self.token[1..self.token.len() - 1];
                    let plain =
                        memchr::memchr(b'\\', body).is_none() && body.iter().all(|c| *c >= 32);
                    let v = if plain {
                        lossy(body)
                    } else {
                        match unescape(body) {
                            Ok(r) => lossy(&r),
                            Err(m) => return self.err(m),
                        }
                    };
                    self.state = State::Normal;
                    self.token.clear();
                    return self.scalar(Value::Str(v), false);
                }
                return Ok(());
            }
            _ => {}
        }
        let space = is_ws(c);
        self.last_ws = space;
        if !ends_bare(c) {
            self.state = State::Bare;
            self.token.push(c);
            return Ok(());
        }
        if self.state == State::Bare {
            self.finish_atom(false)?;
        }
        match c {
            b'"' => {
                self.state = State::Str;
                self.token.push(c);
                Ok(())
            }
            b':' => self.field(),
            b',' => self.comma(),
            b'[' | b'{' => self.open(c == b'['),
            b']' | b'}' => self.close(c == b']'),
            _ => Ok(()),
        }
    }

    fn finish(&mut self) -> P<()> {
        self.ended = true;
        if self.state == State::Seek && (self.line != 1 || self.col != 0 || self.abandoned) {
            return self.err("Unfinished abandoned text at EOF");
        }
        if self.state == State::Bare {
            self.finish_atom(true)?;
        }
        if matches!(self.state, State::Str | State::Escaped) {
            return self.err("Unfinished string at EOF");
        }
        if !self.levels.is_empty() {
            return self.err("Unfinished JSON term at EOF");
        }
        Ok(())
    }

    /// The next value or event, reading no further than it has to.
    pub fn next(&mut self, d: &[u8], at: &mut usize, eof: bool) -> P<Option<Value>> {
        while self.ready.is_empty() {
            if *at >= d.len() {
                if eof && !self.ended {
                    self.finish()?;
                    continue;
                }
                return Ok(None);
            }
            // Runs of plain string bytes, and of a number or a word, need no state changes.
            if matches!(self.state, State::Str | State::Bare) && !self.seq {
                let rest = &d[*at..];
                let n = match self.state {
                    State::Str => find_special(rest),
                    _ => rest.iter().take_while(|c| !ends_bare(**c)).count(),
                };
                if n > 0 {
                    self.token.extend_from_slice(&d[*at..*at + n]);
                    self.col += n;
                    self.last_ws = false;
                    *at += n;
                    continue;
                }
            }
            let c = d[*at];
            *at += 1;
            self.byte(c)?;
        }
        Ok(self.ready.pop())
    }

    /// Continues as if inside an array that has just had an element.
    pub fn after_element(&mut self) {
        // An empty reader always has room for one container.
        let _ = self.open(true);
        self.pending = Some(Value::Null);
    }

    pub fn at(&self, msg: &str) -> String {
        format!("{msg} at line {}, column {}", self.line, self.col)
    }

    /// Reads one top-level value; a scalar ends before an adjacent `[`, `{`, or `"`, and at the end
    /// of `d` when `ended` says that something else follows.
    pub fn record(&mut self, d: &[u8], at: &mut usize, eof: bool, ended: bool) -> P<Option<Value>> {
        while self.ready.is_empty() {
            let Some(&c) = d.get(*at) else {
                if ended && self.state == State::Bare {
                    // An error names the column after the word.
                    self.col += 1;
                    self.finish_atom(false)?;
                    self.col -= 1;
                    break;
                }
                if !eof {
                    return Ok(None);
                }
                self.finish()?;
                break;
            };
            if self.levels.is_empty()
                && self.state == State::Bare
                && matches!(c, b'[' | b'{' | b'"')
            {
                self.finish_atom(false)?;
                break;
            }
            self.byte(c)?;
            *at += 1;
        }
        Ok(self.ready.pop())
    }
}

pub fn strip_bom(d: &[u8]) -> &[u8] {
    d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(d)
}

/// Exactly one value, as `fromjson` and `--argjson` need it.
pub fn single(d: &[u8], keys: &mut Keys) -> P<Value> {
    if let Ok((v, n)) = parse_doc(d, true, keys)
        && d[n..].iter().all(|c| is_ws(*c))
    {
        return Ok(v);
    }
    let (mut r, mut at) = (Reader::new(Mode::Values, false), 0);
    let Some(v) = r.next(d, &mut at, true)? else {
        return Err("Expected JSON value".into());
    };
    if r.next(d, &mut at, true)?.is_some() {
        return Err("Unexpected extra JSON values".into());
    }
    Ok(v)
}

/// Every value of a file, for `--slurpfile` and data modules.
pub fn all(d: &[u8], keys: &mut Keys) -> P<Value> {
    let (mut r, mut at, mut out) = (Reader::new(Mode::Values, false), 0, vec![]);
    loop {
        if r.is_idle() {
            let ws = d[at..].iter().take_while(|c| is_ws(**c)).count();
            if let Ok((v, n)) = parse_doc(&d[at + ws..], true, keys) {
                r.advance(&d[at..at + ws + n]);
                at += ws + n;
                out.push(v);
                continue;
            }
        }
        match r.next(d, &mut at, true)? {
            Some(v) => out.push(v),
            None => return Ok(Value::Arr(Rc::new(out))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_and_loose_readers_agree() {
        let mut keys = Keys::new();
        for t in [
            "[1,2.50,-0,{\"a\":\"\\u00e9\\n\",\"b\":[]}]",
            "{\"a\":1,\"b\":2,\"a\":3}",
            " \"\\ud83d\\ude00\\udc00\" ",
            "12345678901234567890",
        ] {
            let Ok((a, _)) = parse_doc(t.as_bytes(), true, &mut keys) else {
                panic!("declined {t}")
            };
            let b = Reader::new(Mode::Values, false).next(t.as_bytes(), &mut 0, true);
            assert_eq!(a.to_json(), b.unwrap().unwrap().to_json());
        }
    }

    #[test]
    fn a_truncated_document_asks_for_more() {
        let t = b"{\"a\":[1,true,\"x\\u00e9\",1.5e+3,null]} ";
        for n in 0..t.len() - 1 {
            let r = parse_doc(&t[..n], false, &mut Keys::new());
            assert!(matches!(r, Err(Decline::More)), "{n}");
        }
    }

    #[test]
    fn invalid_utf8_becomes_one_replacement_per_run() {
        assert_eq!(lossy(b"a\xe2\x82b").as_str(), "a\u{fffd}b");
        assert_eq!(lossy(b"a\xed\xa0\x80b").as_str(), "a\u{fffd}b");
        assert_eq!(lossy(b"\xff\xfe").as_str(), "\u{fffd}\u{fffd}");
    }
}
