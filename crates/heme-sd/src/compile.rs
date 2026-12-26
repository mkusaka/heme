//! Templates, the special shapes of FIND, and the choice of an engine.
use crate::class::{AsciiBits, ClassAscii, ClassRange};
use crate::litchain::{LitChain, Segment};
use crate::literal::{Fixed, LineLit};
use crate::needle::Needle;
use crate::pivot::{Pivot, detect_pivot_swap_byte};
use crate::regex::{Regex, RegexCap};
use crate::replace::{CapPart, Engine, Error, Flags, StreamMeta, is_ident};
use heme_regex::{
    CompileOptions, Matcher, Parsed, PatternInfo, Refused, is_match_bytes, parse_unicode,
    pike_from_parsed,
};
use std::cell::RefCell;
use std::ops::Range;

fn is_meta(b: u8) -> bool {
    br"\.^$*+?()[]{}|".contains(&b)
}

fn is_plain_literal(s: &str) -> bool {
    !s.bytes().any(is_meta)
}

fn is_plain_ascii_lit(b: u8) -> bool {
    (1..=b'~').contains(&b) && !is_meta(b)
}

// ---- Shapes of FIND ----

fn shorthand_bits(b: u8) -> Option<AsciiBits> {
    let mut s = AsciiBits::range(b'0', b'9');
    match b {
        b'd' => {}
        b'w' => {
            s.union(AsciiBits::range(b'A', b'Z'));
            s.union(AsciiBits::range(b'a', b'z'));
            s.insert(b'_');
        }
        _ => return None,
    }
    Some(s)
}

/// `(`, `(?<name>` or `(?P<name>` at `i`: where the body starts, and the name.
fn parse_group_open(s: &str, i: usize) -> Option<(usize, &str)> {
    let body = s[i..].strip_prefix('(')?;
    if !body.starts_with('?') {
        return (!body.is_empty()).then_some((i + 1, ""));
    }
    let name = body
        .strip_prefix("?<")
        .or_else(|| body.strip_prefix("?P<"))?;
    let len = name.bytes().take_while(|b| is_ident(*b)).count();
    if len == 0 || name.as_bytes()[0].is_ascii_digit() || name.as_bytes().get(len) != Some(&b'>') {
        return None;
    }
    Some((s.len() - name.len() + len + 1, &name[..len]))
}

/// The end and the members of a class, and whether it holds a shorthand such as `\w`, whose
/// Unicode members are missing here.
type ParsedClass = (usize, AsciiBits, bool);

/// `[...]` with plain ASCII members, and with `short` also `\d` and `\w`, inside or alone.
/// Whatever the regex syntax might read in another way is left to it.
pub fn parse_ascii_class_ex(s: &str, from: usize, short: bool) -> Option<ParsedClass> {
    let b = s.as_bytes();
    if short && b.get(from) == Some(&b'\\') {
        return Some((from + 2, shorthand_bits(*b.get(from + 1)?)?, true));
    }
    let mut i = from + 1;
    if b.get(from) != Some(&b'[') || matches!(b.get(i)?, b'^' | b']') {
        return None;
    }
    let plain = |b: u8| matches!(b, 0x20..=0x7e) && !br"\[&~".contains(&b);
    let (mut set, mut unicode) = (AsciiBits::default(), false);
    loop {
        let (c, next) = (*b.get(i)?, b.get(i + 1));
        // A range needs another member behind the dash.
        let range_end = b.get(i + 2).filter(|e| next == Some(&b'-') && **e != b']');
        if c == b']' {
            break;
        }
        if c == b'\\' && short && next.is_some() {
            if b.get(i + 2) == Some(&b'-') && b.get(i + 3).is_some_and(|e| *e != b']') {
                return None;
            }
            set.union(shorthand_bits(*next?)?);
            unicode = true;
            i += 2;
        } else if !plain(c) {
            return None;
        } else if let Some(&e) = range_end {
            if c == b'-' || e == b'-' || !plain(e) || e < c {
                return None;
            }
            set.union(AsciiBits::range(c, e));
            i += 3;
        } else {
            if c == b'-' && next == Some(&b'-') {
                return None;
            }
            set.insert(c);
            i += 1;
        }
    }
    (!set.is_empty()).then_some((i + 1, set, unicode))
}

fn parse_ascii_class_plus(s: &str, from: usize, short: bool) -> Option<ParsedClass> {
    let (end, set, unicode) = parse_ascii_class_ex(s, from, short)?;
    let rest = s[end..].strip_prefix('+')?;
    (!rest.starts_with('?')).then_some((end + 1, set, unicode))
}

struct PivotSpec<'a> {
    left: AsciiBits,
    byte: u8,
    right: AsciiBits,
    names: [&'a str; 2],
    needs_ascii: bool,
}

/// `(CLASS+)c(CLASS+)` with a separator that neither class holds.
fn parse_pivot_pair(find: &str) -> Option<PivotSpec<'_>> {
    let (at, n1) = parse_group_open(find, 0)?;
    let (end, left, u1) = parse_ascii_class_plus(find, at, true)?;
    let &[b')', byte, ..] = &find.as_bytes()[end..] else {
        return None;
    };
    if !matches!(byte, 0x20..=0x7e) || is_meta(byte) || left.has(byte) {
        return None;
    }
    let (at, n2) = parse_group_open(find, end + 2)?;
    if !n1.is_empty() && n1 == n2 {
        return None;
    }
    let (end, right, u2) = parse_ascii_class_plus(find, at, true)?;
    (&find[end..] == ")" && !right.has(byte)).then_some(PivotSpec {
        left,
        byte,
        right,
        names: [n1, n2],
        needs_ascii: u1 || u2,
    })
}

/// Recognizes `LIT(BODY)LIT` with one unquantified group, and no groups, alternation or lazy
/// repeats in `BODY`. Returns the lengths of the literals.
fn detect_fixed_single_cap(pat: &str) -> Option<(usize, usize)> {
    let b = pat.as_bytes();
    let pre = b.iter().take_while(|b| is_plain_ascii_lit(**b)).count();
    if b.get(pre) != Some(&b'(') || b.get(pre + 1) == Some(&b'?') {
        return None;
    }
    let (mut i, mut in_class, mut class_first) = (pre + 1, false, false);
    loop {
        let c = *b.get(i)?;
        if c == b'\\' {
            b.get(i + 1)?;
            i += 2;
            class_first &= !in_class;
            continue;
        }
        if in_class {
            if c == b'[' {
                return None;
            }
            in_class = c != b']' || class_first;
            class_first = false;
            i += 1;
            continue;
        }
        i += 1;
        match c {
            b'[' => {
                in_class = true;
                class_first = true;
                i += usize::from(b.get(i) == Some(&b'^'));
            }
            b'(' | b'|' => return None,
            b'*' | b'+' | b'?' | b'}' if b.get(i) == Some(&b'?') => return None,
            b')' => break,
            _ => {}
        }
    }
    let suffix = &b[i..];
    let plain = suffix.iter().all(|b| is_plain_ascii_lit(*b));
    plain.then_some((pre, suffix.len()))
}

fn ascii_word_edges(s: &str) -> bool {
    let b = s.as_bytes();
    b.first().is_some_and(|b| is_ident(*b)) && b.last().is_some_and(|b| is_ident(*b))
}

fn literal_run(s: &str, from: usize) -> usize {
    let plain = |b: &u8| is_plain_ascii_lit(*b) && *b != b'\n';
    from + s.as_bytes()[from..].iter().take_while(|b| plain(b)).count()
}

/// A literal, then up to four `CLASS+` (grouped or not) with a literal between them.
fn parse_litchain_engine(find: &str, repl: &str) -> Option<LitChain> {
    let mut i = literal_run(find, 0);
    if i == 0 || i >= find.len() {
        return None;
    }
    let lead = &find[..i];
    let (mut segments, mut names) = (vec![], vec![]);
    let mut min_len = lead.len();
    while i < find.len() {
        if segments.len() == 4 {
            return None;
        }
        let grouped = find.as_bytes()[i] == b'(';
        let mut name = "";
        if grouped {
            (i, name) = parse_group_open(find, i)?;
        }
        let (end, set, _) = parse_ascii_class_plus(find, i, false)?;
        // A class that holds the whole lead could be scanned again from every lead inside it.
        if lead.bytes().all(|b| set.has(b)) {
            return None;
        }
        i = end;
        let mut group = 0;
        if grouped {
            if find.as_bytes().get(i) != Some(&b')') || !name.is_empty() && names.contains(&name) {
                return None;
            }
            i += 1;
            names.push(name);
            group = names.len();
        }
        let from = i;
        i = literal_run(find, from);
        let sep = &find.as_bytes()[from..i];
        if sep.first().map_or(i < find.len(), |b| set.has(*b)) {
            return None;
        }
        min_len += 1 + sep.len();
        let sep = sep.to_vec();
        segments.push(Segment { set, group, sep });
    }
    let parts = parse_template_parts(repl, false, |key| {
        let number = match key.as_bytes() {
            [b @ b'0'..=b'4'] => Some(usize::from(b - b'0')),
            _ => None,
        };
        number
            .filter(|n| *n <= names.len())
            .or_else(|| names.iter().position(|n| *n == key).map(|p| p + 1))
            .ok_or("unsupported litchain capture")
    })
    .ok()?;
    Some(LitChain {
        lead: Needle::new(lead.as_bytes(), false),
        segments,
        parts,
        min_len,
    })
}

// ---- Templates ----

/// Splits a `$`-template at `$$`, `$key` and `${key}`. A `$` before anything else stands for
/// itself if `bare` allows it.
fn parse_template_parts(
    raw: &str,
    bare: bool,
    resolve: impl Fn(&str) -> Result<usize, &'static str>,
) -> Result<Vec<CapPart>, Refused> {
    let b = raw.as_bytes();
    let (mut parts, mut lit) = (vec![], vec![]);
    let refuse = |r: Range<usize>, why: &str| {
        let why = format!("{why} in replacement template");
        let (from, to) = (r.start, r.end);
        Err(Refused { from, to, why })
    };
    let mut i = 0;
    while i < b.len() {
        let dollar = memchr::memchr(b'$', &b[i..]).map_or(b.len(), |p| i + p);
        lit.extend_from_slice(&b[i..dollar]);
        i = dollar;
        let (key, end) = match b.get(i + 1) {
            _ if i == b.len() => break,
            Some(b'$') => {
                lit.push(b'$');
                i += 2;
                continue;
            }
            Some(b'{') => {
                let start = i + 2;
                let is_key = |b: &u8| !b.is_ascii() || is_ident(*b) || b".[]".contains(b);
                let close = start + b[start..].iter().take_while(|b| is_key(b)).count();
                if b.get(close) != Some(&b'}') {
                    return refuse(i..b.len(), "unclosed `${` capture reference");
                }
                if close == start {
                    return refuse(i..close + 1, "empty `${}` capture reference");
                }
                (&raw[start..close], close + 1)
            }
            Some(c) if is_ident(*c) => {
                let end = i + 1 + b[i + 1..].iter().take_while(|b| is_ident(**b)).count();
                (&raw[i + 1..end], end)
            }
            _ if bare => {
                lit.push(b'$');
                i += 1;
                continue;
            }
            _ => return refuse(i..i + 1, "bare `$`"),
        };
        let index = match resolve(key) {
            Ok(n) => n,
            Err(why) => return refuse(i..end, why),
        };
        if !lit.is_empty() {
            parts.push(CapPart::Literal(std::mem::take(&mut lit)));
        }
        parts.push(CapPart::Group(index));
        i = end;
    }
    if !lit.is_empty() {
        parts.push(CapPart::Literal(lit));
    }
    Ok(parts)
}

/// A template that names nothing but the whole match, which cannot fail whatever FIND is.
pub fn parse_simple_template(raw: &str) -> Option<Vec<CapPart>> {
    parse_template_parts(raw, true, |k| if k == "0" { Ok(0) } else { Err("") }).ok()
}

pub fn parse_pivot_template(raw: &str, names: [&str; 2]) -> Option<Vec<CapPart>> {
    let resolve = |key: &str| match key {
        "0" => Ok(0),
        _ if key == "1" || key == names[0] => Ok(1),
        _ if key == "2" || key == names[1] => Ok(2),
        _ => Err("unsupported pivot capture group"),
    };
    parse_template_parts(raw, false, resolve).ok()
}

pub fn compile_cap_template(raw: &str, m: &Matcher) -> Result<Vec<CapPart>, Refused> {
    parse_template_parts(raw, true, |key| {
        if key.bytes().all(|b| b.is_ascii_digit())
            && let Ok(n) = key.parse::<u64>()
        {
            return match usize::try_from(n) {
                Ok(n) if n <= m.capture_names().len() => Ok(n),
                _ => Err("capture group index out of range"),
            };
        }
        m.capture_index(key).ok_or("unknown capture group name")
    })
}

/// Decodes the backslash escapes of a replacement. As in `sd`, one invalid escape leaves all of
/// them as they were.
fn unescape_replacement(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(p) = rest.find('\\') {
        out.push_str(&rest[..p]);
        let c = *rest.as_bytes().get(p + 1)?;
        let tail = &rest[p + 1..];
        let (decoded, len) = match c {
            b'n' => ('\n', 1),
            b'r' => ('\r', 1),
            b't' => ('\t', 1),
            b'b' => ('\x08', 1),
            b'f' => ('\x0c', 1),
            b'\\' | b'"' | b'\'' => (char::from(c), 1),
            b'x' | b'u' => {
                let len = if c == b'x' { 3 } else { 5 };
                let digits = tail.get(1..len)?;
                if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                let v = u32::from_str_radix(digits, 16).ok()?;
                (char::from_u32(v)?, len)
            }
            b'0'..=b'7' => {
                let max = if c <= b'3' { 3 } else { 2 };
                let octal = |b: &u8| (b'0'..=b'7').contains(b);
                let len = tail.bytes().take(max).take_while(octal).count();
                if len < 2 {
                    return None;
                }
                let v = u32::from_str_radix(&tail[..len], 8).ok()?;
                (char::from_u32(v)?, len)
            }
            _ => return None,
        };
        out.push(decoded);
        rest = &tail[len..];
    }
    out.push_str(rest);
    Some(out)
}

/// The text of a template that depends on nothing but one fixed match.
fn flatten_template(template: &[CapPart], matched: &str) -> Vec<u8> {
    let mut out = vec![];
    for p in template {
        out.extend_from_slice(match p {
            CapPart::Literal(t) => t,
            CapPart::Group(_) => matched.as_bytes(),
        });
    }
    out
}

fn single_literal_repl(template: &[CapPart]) -> Option<Vec<u8>> {
    match template {
        [] => Some(vec![]),
        [CapPart::Literal(t)] => Some(t.clone()),
        _ => None,
    }
}

// ---- Engines ----

fn escape_regex(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        if c.is_ascii() && is_meta(c as u8) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn build_pattern(find: &str, fixed: bool, f: Flags) -> String {
    let core = if fixed {
        escape_regex(find)
    } else {
        find.to_string()
    };
    let wrapped = if f.whole_word {
        format!(r"\b(?:{core})\b")
    } else {
        core
    };
    if fixed {
        let prefix = if f.ignore_case { "(?i)" } else { "" };
        return format!("{prefix}{wrapped}");
    }
    let mut flags = String::new();
    for (on, c) in [(f.ignore_case, 'i'), (f.multiline, 'm'), (f.dot_all, 's')] {
        if on {
            flags.push(c);
        }
    }
    match (&flags[..], wrapped.strip_prefix('^')) {
        ("", _) => wrapped,
        ("i", Some(rest)) if !f.whole_word => format!("^(?i){rest}"),
        _ => format!("(?{flags}){wrapped}"),
    }
}

fn has_unescaped_dollar(pat: &str) -> bool {
    let mut b = pat.bytes();
    while let Some(c) = b.next() {
        match c {
            b'\\' => drop(b.next()),
            b'$' => return true,
            _ => {}
        }
    }
    false
}

/// Whether some `(?...-...m...)` turns multi-line mode off.
fn has_inline_neg_m(pat: &str) -> bool {
    let b = pat.as_bytes();
    let mut i = 0;
    while i + 3 < b.len() {
        if b[i] == b'\\' {
            i += 2;
            continue;
        }
        if b[i..].starts_with(b"(?") {
            let mut negative = false;
            for c in b[i + 2..].iter().take_while(|c| !b"):".contains(c)) {
                match c {
                    b'-' => negative = true,
                    b'm' if negative => return true,
                    b'i' | b'm' | b's' | b'u' | b'U' | b'x' | b'R' => {}
                    _ => break,
                }
            }
        }
        i += 1;
    }
    false
}

/// Whether the flags in front turn multi-line mode on for all of `pat`, so that every `$` also
/// matches before a newline.
fn is_global_multiline(pat: &str) -> bool {
    if has_inline_neg_m(pat) {
        return false;
    }
    let (mut rest, mut on) = (pat, false);
    while let Some(inner) = rest.strip_prefix("(?") {
        let Some((flags, after)) = inner.split_once(')') else {
            break;
        };
        if !flags.bytes().all(|b| b"imsuUxR-".contains(&b)) {
            break;
        }
        on |= flags.split('-').next().unwrap().contains('m');
        rest = after;
    }
    on
}

/// Whether FIND is 2 to 32 literals none of which starts another. The DFA's longest match is then
/// the only one, so the order of the alternatives does not matter.
fn is_prefix_free_lit_alt(find: &str, ignore_case: bool) -> bool {
    let folds_outside_ascii = |b: u8| !b.is_ascii() || matches!(b | 32, b'k' | b's');
    let arms: Vec<&[u8]> = find.split('|').map(str::as_bytes).collect();
    let plain = |a: &&[u8]| {
        !a.is_empty()
            && !a
                .iter()
                .any(|b| is_meta(*b) || ignore_case && folds_outside_ascii(*b))
    };
    let starts = |a: &[u8], b: &[u8]| {
        b.get(..a.len()).is_some_and(|b| {
            if ignore_case {
                a.eq_ignore_ascii_case(b)
            } else {
                a == b
            }
        })
    };
    (2..=32).contains(&arms.len())
        && arms.iter().all(plain)
        && (1..arms.len()).all(|n| arms[..n].iter().all(|a| !starts(a, arms[n])))
}

struct Compiled {
    parsed: Parsed,
    info: PatternInfo,
    matcher: Matcher,
    meta: StreamMeta,
}

impl Compiled {
    fn new(find: &str, fixed: bool, flags: Flags) -> Result<Self, Refused> {
        let pat = build_pattern(find, fixed, flags);
        let parsed = parse_unicode(&pat)?;
        let info = parsed.info();
        let matcher = Matcher::from_parsed(&parsed, CompileOptions::default())?;
        let can_match_empty = is_match_bytes(&matcher, b"");
        let start_anchor = info.anchored_start || info.mixed_anchor || pat.contains(r"\A");
        let end_anchor =
            pat.contains(r"\z") || has_unescaped_dollar(&pat) && !is_global_multiline(&pat);
        let lookahead = pat.contains("(?!");
        let strip_nl = info.has_multiline || can_match_empty;
        let word_edge =
            flags.whole_word || [r"\b", r"\B", r"\<", r"\>"].iter().any(|e| pat.contains(e));
        let meta = StreamMeta {
            line_safe: !info.can_match_newline
                && !start_anchor
                && !end_anchor
                && !(strip_nl && lookahead),
            strip_nl,
            can_match_empty,
            span_local: !start_anchor
                && !end_anchor
                && !info.has_multiline
                && !lookahead
                && !word_edge,
        };
        Ok(Self {
            parsed,
            info,
            matcher,
            meta,
        })
    }
}

pub fn make_fixed(needle: &[u8], repl: &[u8], whole_word: bool) -> Engine {
    Engine::Fixed(Box::new(Fixed::new(needle, repl, whole_word, false)))
}

fn make_fixed_ci(find: &str, repl: &[u8], flags: Flags) -> Result<Option<Engine>, Error> {
    if find.is_empty() || !find.is_ascii() || flags.whole_word && !ascii_word_edges(find) {
        return Ok(None);
    }
    let has_ks = find.contains(['k', 'K', 's', 'S']);
    if has_ks && find.contains('\n') {
        return Ok(None);
    }
    let fallback = if has_ks {
        let template = vec![CapPart::Literal(repl.to_vec())];
        let c = Compiled::new(find, true, flags).map_err(Error::Regex)?;
        Some(Box::new(Regex {
            matcher: c.matcher,
            choice_pike: None,
            template,
            meta: StreamMeta {
                span_local: !flags.whole_word,
                ..c.meta
            },
        }))
    } else {
        None
    };
    let lit = Box::new(Fixed::new(find.as_bytes(), repl, flags.whole_word, true));
    Ok(Some(Engine::FixedCi { lit, fallback }))
}

/// The literal inside `\b...\b`, or FIND itself.
fn strip_word_bounds(find: &str) -> (&str, bool) {
    let inner = find
        .strip_prefix(r"\b")
        .and_then(|s| s.strip_suffix(r"\b"))
        .filter(|s| !s.is_empty());
    inner.map_or((find, false), |s| (s, true))
}

fn line_literal(find: &str, template: &[CapPart]) -> Option<LineLit> {
    let core = find.strip_prefix('^');
    let start = core.is_some();
    let core = core.unwrap_or(find);
    let end = core.ends_with('$');
    let core = core.strip_suffix('$').unwrap_or(core);
    if !(start || end) || core.is_empty() || !is_plain_literal(core) || core.contains('\n') {
        return None;
    }
    Some(LineLit {
        needle: Needle::new(core.as_bytes(), false),
        repl: flatten_template(template, core),
        start,
        end,
    })
}

/// `[lo-hi]+` in exactly this form.
fn class_range(find: &str) -> Option<(u8, u8)> {
    let &[b'[', lo, b'-', hi, b']', b'+'] = find.as_bytes() else {
        return None;
    };
    let ok = |b: u8| !br"[\]^-".contains(&b);
    (lo >= 0x20 && hi <= 0x7e && lo <= hi && ok(lo) && ok(hi)).then_some((lo, hi))
}

pub fn compile_engine(
    find: &str,
    raw_repl: &str,
    fixed: bool,
    flags: Flags,
) -> Result<Engine, Error> {
    let decoded = if fixed {
        None
    } else {
        unescape_replacement(raw_repl)
    };
    let repl = decoded.as_deref().unwrap_or(raw_repl);
    if fixed {
        if !flags.ignore_case && (!flags.whole_word || ascii_word_edges(find)) {
            return Ok(make_fixed(
                find.as_bytes(),
                repl.as_bytes(),
                flags.whole_word,
            ));
        }
        if flags.ignore_case
            && let Some(ci) = make_fixed_ci(find, repl.as_bytes(), flags)?
        {
            return Ok(ci);
        }
    }
    let simple = if fixed {
        Some(vec![CapPart::Literal(repl.into())])
    } else {
        parse_simple_template(repl)
    };
    let (inner, bounded) = strip_word_bounds(find);
    let whole_word = flags.whole_word || bounded;
    let word_literal = is_plain_literal(inner) && (!whole_word || ascii_word_edges(inner));
    let mut ascii_pivot = None;
    if !fixed && !flags.ignore_case {
        if let Some(template) = &simple {
            if word_literal {
                let repl = flatten_template(template, inner);
                return Ok(make_fixed(inner.as_bytes(), &repl, whole_word));
            }
            if !flags.whole_word
                && flags.multiline
                && let Some(l) = line_literal(find, template)
            {
                return Ok(Engine::LineLit(Box::new(l)));
            }
            if !flags.whole_word
                && let Some(repl) = single_literal_repl(template)
            {
                if let Some((lo, hi)) = class_range(find) {
                    return Ok(Engine::ClassRange(ClassRange { lo, hi, repl }));
                }
                if let Some((end, set, _)) = parse_ascii_class_plus(find, 0, false)
                    && end == find.len()
                {
                    return Ok(Engine::ClassAscii(Box::new(ClassAscii::new(set, repl))));
                }
            }
        } else if !flags.whole_word
            && let Some(spec) = parse_pivot_pair(find)
            && let Some(parts) = parse_pivot_template(repl, spec.names)
        {
            let pivot = Box::new(Pivot {
                left: spec.left,
                byte: spec.byte,
                right: spec.right,
                swap: detect_pivot_swap_byte(&parts),
                parts,
            });
            if !spec.needs_ascii {
                return Ok(Engine::PivotPair(pivot));
            }
            ascii_pivot = Some(pivot);
        }
        if !flags.whole_word
            && let Some(chain) = parse_litchain_engine(find, repl)
        {
            return Ok(Engine::LitChain(Box::new(chain)));
        }
    } else if !fixed
        && word_literal
        && let Some(lit) = simple.as_deref().and_then(single_literal_repl)
    {
        let flags = Flags {
            whole_word,
            ..flags
        };
        if let Some(ci) = make_fixed_ci(inner, &lit, flags)? {
            return Ok(ci);
        }
    }
    let Compiled {
        parsed,
        info,
        matcher,
        meta,
    } = Compiled::new(find, fixed, flags).map_err(Error::Regex)?;
    let flat = matcher.has_flat_dfa();
    if let Some(template) = simple {
        let ordered = info.has_choice && flat && !is_prefix_free_lit_alt(find, flags.ignore_case);
        let pike = ordered.then(|| pike_from_parsed(&parsed)).transpose();
        return Ok(Engine::Regex(Box::new(Regex {
            matcher,
            choice_pike: pike.map_err(Error::Regex)?,
            template,
            meta,
        })));
    }
    let parts = compile_cap_template(repl, &matcher).map_err(Error::Template)?;
    let pike = pike_from_parsed(&parsed).map_err(Error::Regex)?;
    let lead = match &info.lead_literals[..] {
        [one] if !flat && !flags.ignore_case && !info.anchored_start => one.clone().into(),
        _ => vec![],
    };
    let single = !fixed
        && !flags.ignore_case
        && !flags.whole_word
        && flat
        && meta.span_local
        && !info.has_choice
        && !info.has_lazy
        && info.captures == 1;
    let regex = Box::new(RegexCap {
        work: RefCell::new(pike.work()),
        matcher,
        pike,
        parts,
        tpl_len: repl.len(),
        lead,
        meta,
        cap1_wrap: detect_fixed_single_cap(find).filter(|_| single),
    });
    Ok(match ascii_pivot {
        Some(p) if meta.line_safe => Engine::PivotAscii(p, regex),
        _ => Engine::RegexCap(regex),
    })
}
