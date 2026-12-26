//! Reads GNU sed's BRE and ERE and rewrites them for `heme-regex`.
use crate::err::{Res, SedError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    Bre,
    Ere,
}

#[derive(Clone, Copy, Default)]
pub struct Flags {
    pub icase: bool,
    pub multiline: bool,
    pub null_data: bool,
    pub posix: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ByteSet([u64; 4]);

impl ByteSet {
    fn add(&mut self, b: u8) {
        self.0[usize::from(b >> 6)] |= 1 << (b & 63);
    }
    fn remove(&mut self, b: u8) {
        self.0[usize::from(b >> 6)] &= !(1 << (b & 63));
    }
    fn range(&mut self, lo: u8, hi: u8) {
        (lo..=hi).for_each(|b| self.add(b));
    }
    pub fn table(&self) -> [bool; 256] {
        std::array::from_fn(|b| self.has(b as u8))
    }
    /// The members as `(first, length - 1)` when they are one run of bytes.
    pub fn as_range(&self) -> Option<(u8, u8)> {
        let lo = (0..=255).find(|b| self.has(*b))?;
        let hi = (0..=255).rfind(|b| self.has(*b))?;
        (lo..=hi).all(|b| self.has(b)).then_some((lo, hi - lo))
    }
    #[inline]
    pub fn has(&self, b: u8) -> bool {
        self.0[usize::from(b >> 6)] >> (b & 63) & 1 != 0
    }
    fn negate(&mut self) {
        self.0.iter_mut().for_each(|w| *w = !*w);
    }
    fn union(&mut self, o: &Self) {
        self.0.iter_mut().zip(o.0).for_each(|(a, b)| *a |= b);
    }
}

const UNMATCHED_BRACKET: &str = "Unmatched [, [^, [:, [., or [=";
const BAD_PRECEDING: &str = "Invalid preceding regular expression";

fn bad<T>(m: &str) -> Res<T> {
    Err(SedError::usage(m))
}

// ---- GNU one-byte escapes and bounds ----

/// Whether `\c\<LF>` is accepted. a/i/c text and bracket expressions reject it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EscapedLf {
    Allow,
    Reject,
}

/// Decodes the escape at `i`, just past its backslash, as `(value, next index)`.
pub fn gnu_escape(raw: &[u8], i: usize, lf: EscapedLf) -> Res<Option<(u8, usize)>> {
    let Some(&c) = raw.get(i) else {
        return Ok(None);
    };
    let digits = |radix: u32, max: usize| {
        let mut v = 0u32;
        let mut j = i + 1;
        while j < raw.len() && j <= i + max {
            let Some(d) = char::from(raw[j]).to_digit(radix) else {
                break;
            };
            v = (v * radix + d) % 256;
            j += 1;
        }
        (j > i + 1).then_some((v as u8, j))
    };
    Ok(match c {
        b'a' => Some((7, i + 1)),
        b'f' => Some((12, i + 1)),
        b'n' => Some((b'\n', i + 1)),
        b'r' => Some((b'\r', i + 1)),
        b't' => Some((b'\t', i + 1)),
        b'v' => Some((11, i + 1)),
        b'\\' => Some((b'\\', i + 1)),
        b'x' => digits(16, 2),
        b'o' => digits(8, 3),
        b'd' => digits(10, 3),
        b'c' => match (raw.get(i + 1), raw.get(i + 2)) {
            (None, _) | (Some(b'\\'), None) => None,
            (Some(b'\\'), Some(b'\\')) => Some((b'\\' ^ 64, i + 3)),
            (Some(b'\\'), Some(b'\n')) if lf == EscapedLf::Allow => Some((b'\n' ^ 64, i + 3)),
            (Some(b'\\'), _) => {
                return Err(SedError::usage("recursive escaping after \\c not allowed"));
            }
            (Some(a), _) => Some((a.to_ascii_uppercase() ^ 64, i + 2)),
        },
        _ => None,
    })
}

/// Reads `\{m,n\}` or `{m,n}` at `i` and appends it, with `,n` written as `{0,n}`.
/// Returns the index behind it and the lower bound.
fn interval(raw: &[u8], i: usize, bre: bool, out: &mut String) -> Res<(usize, u64)> {
    let mut j = i + if bre { 2 } else { 1 };
    let number = |j: &mut usize| {
        let start = *j;
        let mut n = 0u64;
        while let Some(d @ b'0'..=b'9') = raw.get(*j) {
            // Large bounds stay large, which is all the engine needs to refuse them.
            if n < 100_000_000 {
                n = n * 10 + u64::from(d - b'0');
            }
            *j += 1;
        }
        (*j > start).then_some(n)
    };
    let min = number(&mut j);
    let comma = raw.get(j) == Some(&b',');
    j += usize::from(comma);
    let max = if comma { number(&mut j) } else { None };
    let close = if bre { &b"\\}"[..] } else { b"}" };
    if !raw[j..].starts_with(close) {
        return bad("Unmatched \\{");
    }
    if min.is_none() && !comma || max.is_some_and(|max| min.is_some_and(|min| min > max)) {
        return bad("Invalid content of \\{\\}");
    }
    let min = min.unwrap_or(0);
    out.push_str(&format!("{{{min}"));
    if comma {
        out.push(',');
        out.extend(max.map(|m| m.to_string()));
    }
    out.push('}');
    Ok((j + close.len(), min))
}

// ---- Bracket expressions ----

fn posix_class(name: &[u8]) -> Option<ByteSet> {
    let mut s = ByteSet::default();
    match name {
        b"alnum" | b"alpha" => {
            s.range(b'A', b'Z');
            s.range(b'a', b'z');
            if name == b"alnum" {
                s.range(b'0', b'9');
            }
        }
        b"blank" => {
            s.add(b'\t');
            s.add(b' ');
        }
        b"cntrl" => {
            s.range(0, 31);
            s.add(127);
        }
        b"digit" => s.range(b'0', b'9'),
        b"graph" => s.range(33, 126),
        b"lower" => s.range(b'a', b'z'),
        b"print" => s.range(32, 126),
        b"punct" => {
            s.range(33, 47);
            s.range(58, 64);
            s.range(91, 96);
            s.range(123, 126);
        }
        b"space" => {
            s.range(9, 13);
            s.add(b' ');
        }
        b"upper" => s.range(b'A', b'Z'),
        b"xdigit" => {
            s.range(b'0', b'9');
            s.range(b'A', b'F');
            s.range(b'a', b'f');
        }
        _ => return None,
    }
    Some(s)
}

enum ClassAtom<'a> {
    Byte(u8),
    Class(&'a [u8]),
}

/// One item inside a bracket expression and the index behind it.
fn read_class_atom(raw: &[u8], i: usize, f: Flags) -> Res<(ClassAtom<'_>, usize)> {
    let Some(&b) = raw.get(i) else {
        return bad(UNMATCHED_BRACKET);
    };
    if b == b'['
        && let Some(&kind @ (b':' | b'.' | b'=')) = raw.get(i + 1)
    {
        let body = &raw[i + 2..];
        let Some(n) = body.windows(2).position(|w| w == [kind, b']']) else {
            return bad(UNMATCHED_BRACKET);
        };
        let next = i + 4 + n;
        if kind == b':' {
            return Ok((ClassAtom::Class(&body[..n]), next));
        }
        if n != 1 {
            return bad("Invalid collation character");
        }
        return Ok((ClassAtom::Byte(body[0]), next));
    }
    if b == b'\\' {
        if i + 1 >= raw.len() {
            return bad(UNMATCHED_BRACKET);
        }
        if !f.posix
            && let Some((v, next)) = gnu_escape(raw, i + 1, EscapedLf::Reject)?
        {
            return Ok((ClassAtom::Byte(v), next));
        }
    }
    Ok((ClassAtom::Byte(b), i + 1))
}

/// One literal byte inside a bracket expression. The engine reads `&&`, `~~` and `[` as
/// operators or a nested class, so they are escaped too.
fn push_class_byte(out: &mut String, b: u8) {
    push_byte(out, b, b"\\]^-[&~");
}

/// A bracket expression in the engine's syntax.
struct Bracket {
    text: String,
    set: ByteSet,
    end: usize,
}

/// Reads the `[...]` at `start`. In multi-line mode a negated class leaves out the newline.
fn parse_bracket(raw: &[u8], start: usize, f: Flags) -> Res<Bracket> {
    let mut i = start + 1;
    let negated = raw.get(i) == Some(&b'^');
    i += usize::from(negated);
    let mut text = String::from("[");
    if negated {
        text.push('^');
        if f.multiline {
            text.push_str("\\n");
        }
    }
    let mut set = ByteSet::default();
    let mut first = true;
    // Whether a `-` at `i` starts the second half of a range.
    let is_range =
        |i: usize| raw.get(i) == Some(&b'-') && raw.get(i + 1).is_some_and(|b| *b != b']');
    loop {
        match raw.get(i) {
            None => return bad(UNMATCHED_BRACKET),
            Some(b']') if !first => break,
            _ => {}
        }
        first = false;
        let (item, next) = read_class_atom(raw, i, f)?;
        i = next;
        let lo = match item {
            ClassAtom::Byte(b) => b,
            ClassAtom::Class(name) => {
                let Some(s) = posix_class(name) else {
                    return bad("Invalid character class name");
                };
                set.union(&s);
                text.push_str(&format!("[:{}:]", String::from_utf8_lossy(name)));
                if is_range(i) {
                    return bad("Invalid range end");
                }
                continue;
            }
        };
        push_class_byte(&mut text, lo);
        if !is_range(i) {
            set.add(lo);
            continue;
        }
        let (ClassAtom::Byte(hi), next) = read_class_atom(raw, i + 1, f)? else {
            return bad("Invalid range end");
        };
        if lo > hi {
            return bad("Invalid range end");
        }
        set.range(lo, hi);
        text.push('-');
        push_class_byte(&mut text, hi);
        i = next;
    }
    if negated {
        set.negate();
        if f.multiline {
            set.remove(b'\n');
        }
    }
    text.push(']');
    Ok(Bracket {
        text,
        set,
        end: i + 1,
    })
}

// ---- Translation ----

/// Appends one byte, with a backslash if it is in `special`.
fn push_byte(out: &mut String, b: u8, special: &[u8]) {
    match b {
        b'\n' => out.push_str("\\n"),
        b'\t' => out.push_str("\\t"),
        b'\r' => out.push_str("\\r"),
        0..=31 | 127.. => out.push_str(&format!("\\x{b:02x}")),
        _ => {
            if special.contains(&b) {
                out.push('\\');
            }
            out.push(char::from(b));
        }
    }
}

fn push_ere_byte(out: &mut String, b: u8) {
    push_byte(out, b, META);
}

/// The bytes that need a backslash to stand for themselves.
const META: &[u8] = b".\\^$*+?()[]{}|";

/// Whether a `$` at `i` sits where GNU sed reads it as an end-of-line anchor.
fn at_end_pos(raw: &[u8], i: usize, bre: bool) -> bool {
    match &raw[i + 1..] {
        [] => true,
        [b'\\', b')' | b'|', ..] => bre,
        [b')' | b'|', ..] => !bre,
        _ => false,
    }
}

/// The bytes of a pattern that is plainly a literal. This never fails: whatever is not plain is
/// left to the translation.
pub fn probe_literal(raw: &[u8], dialect: Dialect) -> Option<Vec<u8>> {
    let bre = dialect == Dialect::Bre;
    let mut out = vec![];
    let mut i = 0;
    while i < raw.len() {
        let (b, at_start) = (raw[i], i == 0);
        match b {
            b'[' | b'.' => return None,
            b'\\' => {
                let c = *raw.get(i + 1)?;
                if bre && b"()|{+?".contains(&c) || b"123456789`'wWsSbB<>".contains(&c) {
                    return None;
                }
                let escape = gnu_escape(raw, i + 1, EscapedLf::Allow).ok()?;
                if escape.is_some() && b"xod".contains(&c) {
                    return None;
                }
                let (v, next) = escape.unwrap_or((c, i + 2));
                out.push(v);
                i = next;
                continue;
            }
            b'^' if at_start || !bre => return None,
            b'$' if !bre || at_end_pos(raw, i, bre) => return None,
            b'*' if !(at_start && bre) => return None,
            b'+' | b'?' | b'|' | b'(' | b')' | b'{' if !bre => return None,
            _ => {}
        }
        out.push(b);
        i += 1;
    }
    Some(out)
}

pub struct Translated {
    pub ere: String,
    pub groups: u32,
    pub has_backref: bool,
    #[cfg(test)]
    pub anchored_end: bool,
    /// The pattern can match nothing, at least in some places.
    pub nullable: bool,
    /// The pattern names the very start or end of the text.
    pub text_anchor: bool,
}

/// What came right before the current position.
#[derive(Clone, Copy, Default)]
struct Scan {
    branch_start: bool,
    after_anchor: bool,
    quantified: bool,
    #[cfg(test)]
    end_anchor: bool,
}

const START: Scan = Scan {
    branch_start: true,
    after_anchor: false,
    quantified: false,
    #[cfg(test)]
    end_anchor: false,
};
const QUANTIFIED: Scan = Scan {
    branch_start: false,
    after_anchor: false,
    quantified: true,
    #[cfg(test)]
    end_anchor: false,
};
const ATOM: Scan = Scan {
    branch_start: false,
    after_anchor: false,
    quantified: false,
    #[cfg(test)]
    end_anchor: false,
};

/// Whether the alternatives read so far can match nothing.
#[derive(Clone, Copy)]
struct Nullable {
    /// One of the finished alternatives can.
    any: bool,
    /// The current one can, apart from its last atom.
    before: bool,
    last: bool,
}

const EMPTY: Nullable = Nullable {
    any: false,
    before: true,
    last: true,
};

impl Nullable {
    fn atom(&mut self, nullable: bool) {
        self.before &= self.last;
        self.last = nullable;
    }

    fn all(self) -> bool {
        self.any || self.before && self.last
    }
}

struct Translator {
    out: String,
    groups: u32,
    /// Where each open group starts, and what was before it.
    group_starts: Vec<(usize, Nullable)>,
    nullable: Nullable,
    /// Where the last atom begins in `out`.
    atom: usize,
    st: Scan,
    #[cfg(test)]
    top_alt: bool,
}

impl Translator {
    fn literal(&mut self, b: u8) {
        self.atom = self.out.len();
        push_ere_byte(&mut self.out, b);
        self.nullable.atom(false);
        self.st = ATOM;
    }

    fn open(&mut self) {
        self.group_starts.push((self.out.len(), self.nullable));
        self.nullable = EMPTY;
        self.atom = self.out.len();
        self.out.push('(');
        // The engine reads at most 64 groups, so there is no need to count further.
        self.groups = (self.groups + 1).min(63);
        self.st = START;
    }

    fn close(&mut self) -> Res<()> {
        let Some((start, outside)) = self.group_starts.pop() else {
            return bad("Unmatched ) or \\)");
        };
        self.atom = start;
        self.out.push(')');
        let inside = self.nullable.all();
        self.nullable = outside;
        self.nullable.atom(inside);
        self.st = ATOM;
        Ok(())
    }

    fn alternate(&mut self) {
        self.out.push('|');
        #[cfg(test)]
        {
            self.top_alt |= self.group_starts.is_empty();
        }
        self.nullable = Nullable {
            any: self.nullable.all(),
            ..EMPTY
        };
        self.st = START;
    }

    /// A repeat behind another one applies to all of it: `a*\+` is `(?:a*)+`, not a lazy `a*`.
    fn wrap_tail(&mut self) {
        if self.st.quantified && self.atom < self.out.len() {
            self.out.insert_str(self.atom, "(?:");
            self.out.push(')');
        }
    }

    /// Appends `*`, `+` or `?`.
    fn repeat(&mut self, c: u8) {
        self.out.push(char::from(c));
        self.nullable.last |= c != b'+';
    }

    fn interval(&mut self, raw: &[u8], i: usize, bre: bool) -> Res<usize> {
        let (next, min) = interval(raw, i, bre, &mut self.out)?;
        self.nullable.last |= min == 0;
        Ok(next)
    }

    fn has_operand(&self) -> bool {
        !self.st.branch_start && !self.st.after_anchor
    }

    /// Prepares for a `*` or a bound. BRE does not stack them.
    fn quantify(&mut self, bre: bool) -> Res<()> {
        if !self.has_operand() || bre && self.st.quantified {
            return bad(BAD_PRECEDING);
        }
        self.wrap_tail();
        self.st = QUANTIFIED;
        Ok(())
    }
}

/// Rewrites `raw` under GNU sed's rules.
///
/// BRE: `\(` `\)` `\{` and, outside POSIX mode, `\|` `\+` `\?` are operators; `^` anchors only at
/// the start of a branch, `$` only at the end of one, and `*` never starts a branch. ERE:
/// `( ) | + ? * {` are operators and their escaped forms are literals.
///
/// `pcre` spells `\<`, `\>` and `$` for the backtracking engine, which would read them another
/// way.
pub fn translate(raw: &[u8], dialect: Dialect, pcre: bool, f: Flags) -> Res<Translated> {
    let bre = dialect == Dialect::Bre;
    let mut t = Translator {
        out: String::new(),
        groups: 0,
        group_starts: vec![],
        nullable: EMPTY,
        atom: 0,
        st: START,
        #[cfg(test)]
        top_alt: false,
    };
    let (mut has_backref, mut text_anchor) = (false, false);
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            b'[' => {
                t.atom = t.out.len();
                let br = parse_bracket(raw, i, f)?;
                t.out.push_str(&br.text);
                t.nullable.atom(false);
                t.st = ATOM;
                i = br.end;
                continue;
            }
            b'.' => {
                t.atom = t.out.len();
                t.out.push('.');
                t.nullable.atom(false);
                t.st = ATOM;
            }
            b'\\' => {
                let Some(&c) = raw.get(i + 1) else {
                    return bad("Trailing backslash");
                };
                match c {
                    b'(' if bre => t.open(),
                    b')' if bre => t.close()?,
                    b'|' if bre && !f.posix => t.alternate(),
                    b'{' if bre => {
                        t.quantify(true)?;
                        i = t.interval(raw, i, true)?;
                        continue;
                    }
                    b'+' | b'?' if bre && !f.posix => {
                        if t.has_operand() {
                            t.wrap_tail();
                            t.repeat(c);
                            t.st = QUANTIFIED;
                        } else {
                            t.literal(c);
                        }
                    }
                    b'1'..=b'9' => {
                        if t.groups < u32::from(c - b'0') {
                            return bad("Invalid back reference");
                        }
                        has_backref = true;
                        t.atom = t.out.len();
                        // A digit behind it must not join in.
                        t.out.push_str(&format!("\\g{{{}}}", char::from(c)));
                        t.nullable.atom(true);
                        t.st = ATOM;
                    }
                    _ => {
                        t.atom = t.out.len();
                        t.st = ATOM;
                        if let Some((v, next)) = gnu_escape(raw, i + 1, EscapedLf::Allow)? {
                            push_ere_byte(&mut t.out, v);
                            t.nullable.atom(false);
                            i = next;
                            continue;
                        }
                        match c {
                            b'`' => t.out.push_str("\\A"),
                            b'\'' => t.out.push_str("\\z"),
                            b'<' if pcre => t.out.push_str("(?<!\\w)(?=\\w)"),
                            b'>' if pcre => t.out.push_str("(?<=\\w)(?!\\w)"),
                            b'w' | b'W' | b's' | b'S' | b'b' | b'B' | b'<' | b'>' => {
                                t.out.push('\\');
                                t.out.push(char::from(c));
                            }
                            _ => push_ere_byte(&mut t.out, c),
                        }
                        t.nullable.atom(b"`'<>bB".contains(&c));
                        text_anchor |= b"`'".contains(&c);
                    }
                }
                i += 2;
                continue;
            }
            b'(' if !bre => t.open(),
            b')' if !bre => t.close()?,
            b'|' if !bre => t.alternate(),
            b'^' if !bre || t.st.branch_start => {
                t.out.push('^');
                t.st = Scan {
                    after_anchor: true,
                    ..ATOM
                };
            }
            b'$' if !bre || at_end_pos(raw, i, bre) => {
                let by_line = f.multiline && !f.null_data;
                t.out.push_str(if pcre && !by_line { "\\z" } else { "$" });
                t.st = Scan {
                    #[cfg(test)]
                    end_anchor: true,
                    ..ATOM
                };
            }
            b'*' if !bre || t.has_operand() => {
                t.quantify(bre)?;
                t.repeat(b'*');
            }
            c @ (b'+' | b'?') if !bre => {
                t.quantify(false)?;
                t.repeat(c);
            }
            b'{' if !bre => {
                t.quantify(false)?;
                i = t.interval(raw, i, false)?;
                continue;
            }
            b => t.literal(b),
        }
        i += 1;
    }
    if !t.group_starts.is_empty() {
        return bad("Unmatched ( or \\(");
    }
    Ok(Translated {
        ere: t.out,
        groups: t.groups,
        has_backref,
        nullable: t.nullable.all(),
        #[cfg(test)]
        anchored_end: t.st.end_anchor && !t.top_alt,
        text_anchor,
    })
}

// ---- Patterns with an engine of their own ----

/// Whether `suffix` is the `+` of the dialect.
fn is_plus(suffix: &[u8], dialect: Dialect, f: Flags) -> bool {
    match dialect {
        Dialect::Bre => !f.posix && suffix == b"\\+",
        Dialect::Ere => suffix == b"+",
    }
}

fn bracket(raw: &[u8], start: usize, f: Flags) -> Option<Bracket> {
    if raw.get(start) != Some(&b'[') {
        return None;
    }
    parse_bracket(raw, start, f).ok()
}

/// `[class]+` or `[class][class]*`, with or without parentheses around it.
pub fn detect_class_plus(raw: &[u8], dialect: Dialect, f: Flags) -> Option<ByteSet> {
    let [open, close] = parens(dialect);
    let inner = raw.strip_prefix(open).and_then(|r| r.strip_suffix(close));
    let inner = inner.unwrap_or(raw);
    let br = bracket(inner, 0, f)?;
    let rest = &inner[br.end..];
    let again =
        || bracket(inner, br.end, f).is_some_and(|b| b.set == br.set && inner[b.end..] == *b"*");
    (is_plus(rest, dialect, f) || again()).then_some(br.set)
}

fn parens(dialect: Dialect) -> [&'static [u8]; 2] {
    match dialect {
        Dialect::Bre => [b"\\(", b"\\)"],
        Dialect::Ere => [b"(", b")"],
    }
}

/// `^[class]*`, `^[class]+`, `[class]*$` or `[class]+$`; the flag is set for the last two.
pub fn detect_anchored_class(raw: &[u8], dialect: Dialect, f: Flags) -> Option<(ByteSet, bool)> {
    let at_end = !raw.starts_with(b"^");
    let raw = raw.strip_prefix(b"^").or_else(|| raw.strip_suffix(b"$"))?;
    let br = bracket(raw, 0, f)?;
    let suffix = &raw[br.end..];
    (suffix == b"*" || is_plus(suffix, dialect, f)).then_some((br.set, at_end))
}

/// One or more bytes of each set around a byte that is in neither. Every match holds exactly one
/// pivot, and each side is the whole run of its set beside it, so a single byte search decides
/// the leftmost-longest match.
pub struct Pair {
    pub left: ByteSet,
    pub byte: u8,
    pub right: ByteSet,
    /// The group number of each side, 0 for none.
    pub groups: [usize; 2],
}

/// The pivot spelled at the start of `raw`, and its length.
fn pivot_at(raw: &[u8], bre: bool) -> Option<(u8, usize)> {
    match *raw {
        [b'\\', c, ..] => {
            let literal = META.contains(&c) && !(bre && b"()|{+?".contains(&c));
            literal.then_some((c, 2))
        }
        [b, ..] => {
            let plain = (b' '..=b'~').contains(&b) && !META.contains(&b);
            plain.then_some((b, 1))
        }
        [] => None,
    }
}

/// `CLASS+ c CLASS+` with optional parentheses around each class.
pub fn detect_pivot_pair(raw: &[u8], dialect: Dialect, f: Flags) -> Option<Pair> {
    let bre = dialect == Dialect::Bre;
    let [open, close] = parens(dialect);
    let plus_len = if bre { 2 } else { 1 };
    // The set, whether it is in parentheses, and what follows.
    let side = |raw: &'_ [u8]| -> Option<(ByteSet, bool, usize)> {
        let grouped = raw.starts_with(open);
        let start = if grouped { open.len() } else { 0 };
        let br = bracket(raw, start, f)?;
        let mut end = br.end + plus_len;
        if !is_plus(raw.get(br.end..end)?, dialect, f) {
            return None;
        }
        if grouped {
            raw[end..].starts_with(close).then_some(())?;
            end += close.len();
        }
        Some((br.set, grouped, end))
    };
    let (left, g1, n) = side(raw)?;
    let raw = &raw[n..];
    let (byte, n) = pivot_at(raw, bre)?;
    let raw = &raw[n..];
    let (right, g2, n) = side(raw)?;
    if n != raw.len() || left.has(byte) || right.has(byte) {
        return None;
    }
    let (g1, g2) = (usize::from(g1), usize::from(g2));
    Some(Pair {
        left,
        byte,
        right,
        groups: [g1, g2 * (g1 + 1)],
    })
}

fn is_plain(b: u8) -> bool {
    (1..=b'~').contains(&b) && !META.contains(&b)
}

/// `LIT(BODY)LIT` with one unquantified group and no group inside: the lengths of the literals,
/// so that the group is the match without them.
pub fn detect_fixed_single_cap(ere: &str) -> Option<(usize, usize)> {
    let b = ere.as_bytes();
    let pre = b.iter().take_while(|b| is_plain(**b)).count();
    if b.get(pre) != Some(&b'(') || b.get(pre + 1) == Some(&b'?') {
        return None;
    }
    let mut i = pre + 1;
    loop {
        match b.get(i)? {
            b'\\' => i += 2,
            b'[' => {
                i += 1;
                i += usize::from(b.get(i) == Some(&b'^'));
                let first = i;
                loop {
                    match b.get(i)? {
                        b'\\' => i += 2,
                        b'[' => return None,
                        b']' if i > first => break,
                        _ => i += 1,
                    }
                }
                i += 1;
            }
            b'(' => return None,
            b')' => break,
            _ => i += 1,
        }
    }
    let suffix = &b[i + 1..];
    suffix
        .iter()
        .all(|b| is_plain(*b))
        .then_some((pre, suffix.len()))
}

/// `LIT[a-b]+`: a plain literal and one range, optionally in parentheses.
pub fn detect_prefixed_range(raw: &[u8], dialect: Dialect, f: Flags) -> Option<(usize, u8, u8)> {
    let pre = raw.iter().take_while(|b| is_plain(**b)).count();
    if pre == 0 {
        return None;
    }
    let (lo, span) = detect_class_plus(&raw[pre..], dialect, f)?.as_range()?;
    Some((pre, lo, span))
}
