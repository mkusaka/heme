//! `test`, `match`, `capture`, `scan`, `split/2`, `splits`, `sub`, and `gsub`.
use crate::ast::Regex as Call;
use crate::eval::{Env, Out, R, Run, fail};
use crate::jstr::JStr;
use crate::ops::Op;
use crate::value::{self, Obj, Value, arith_err};
use heme_regex::{CompileOptions, Matcher, PcreMatcher, Refused, Span, compile_pcre, needs_pcre};
use std::collections::HashMap;
use std::rc::Rc;
use unicode_segmentation::UnicodeSegmentation;

pub struct Entry {
    pub pattern: JStr,
    pub flags: String,
    pub plan: Rc<Plan>,
}

/// Compiled patterns, the least recently used one first.
#[derive(Default)]
pub struct Cache(pub Vec<Entry>);
const CACHE_MAX: usize = 32;

impl Cache {
    /// Checks an entry out. Putting it back makes it the most recent one.
    pub fn take(&mut self, pattern: &str, flags: &str) -> Option<Entry> {
        let same = |e: &Entry| e.pattern.as_str() == pattern && e.flags == flags;
        let i = self.0.iter().rposition(same)?;
        Some(self.0.remove(i))
    }

    pub fn put(&mut self, e: Entry) {
        // A nested evaluation may have compiled the same pattern in the meantime.
        let same = |x: &Entry| x.pattern == e.pattern && x.flags == e.flags;
        if self.0.iter().any(same) {
            return;
        }
        if self.0.len() >= CACHE_MAX {
            self.0.remove(0);
        }
        self.0.push(e);
    }
}

/// Oniguruma's `\y` and `\Y` at the edges of a pattern: a grapheme boundary, or none.
#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Any,
    Break,
    Join,
}

/// The groups of one match, the whole match first.
type Caps = Vec<Option<Span>>;

/// Lookaround, backreferences and `\Z` need the bounded backtracking engine. Ordinary patterns
/// use the linear one with Unicode classes.
enum Regex {
    Fast(Box<Matcher>),
    Pcre(Box<PcreMatcher>),
}

impl Regex {
    fn new(pattern: &str) -> Result<Regex, Refused> {
        if needs_pcre(pattern) {
            return Ok(Regex::Pcre(Box::new(compile_pcre(pattern)?)));
        }
        let options = CompileOptions {
            ucp: true,
            ..CompileOptions::default()
        };
        Ok(Regex::Fast(Box::new(Matcher::compile(pattern, options)?)))
    }

    fn names(&self) -> &[String] {
        match self {
            Regex::Fast(m) => m.capture_names(),
            Regex::Pcre(m) => m.capture_names(),
        }
    }

    fn is_match(&self, s: &str) -> bool {
        match self {
            Regex::Fast(m) => heme_regex::is_match(m, s),
            Regex::Pcre(m) => m.is_match(s.as_bytes()),
        }
    }

    fn captures_at(&self, s: &str, at: usize) -> R<Option<Caps>> {
        let caps = match self {
            Regex::Fast(m) => m
                .captures_at(s, at)
                .map(|c| (0..c.len()).map(|g| c.get(g)).collect()),
            Regex::Pcre(m) => m.captures_at(s.as_bytes(), at),
        };
        // Both engines return byte spans, also for a pattern that selects byte mode.
        let whole = |c: &Caps| c.iter().flatten().all(|g| s.get(g.lo..g.hi).is_some());
        if !caps.as_ref().is_none_or(whole) {
            return fail("Regex failure: invalid UTF-8 match boundary");
        }
        Ok(caps)
    }
}

pub struct Plan {
    re: Regex,
    /// With the `n` flag: the first non-empty match from a fixed start.
    nonempty: Option<Regex>,
    /// With the `l` flag and groups: the pattern pinned to an end.
    end_at: Option<Regex>,
    form: Form,
}

fn at_edge(s: &str, at: usize, e: Edge) -> bool {
    if e == Edge::Any {
        return true;
    }
    let boundary = at == 0 || at == s.len() || s.grapheme_indices(true).any(|(i, _)| i == at);
    boundary == (e == Edge::Break)
}

// ---- translating Oniguruma's syntax

/// Group names seen so far: each maps to the spellings it was given, latest last.
#[derive(Default)]
struct Names {
    all: HashMap<String, Vec<String>>,
    renamed: HashMap<String, String>,
    next: usize,
}

impl Names {
    fn declare(&mut self, re: &str, name: &str) -> String {
        let taken = self.all.contains_key(name);
        let inner = if taken {
            loop {
                let c = format!("g{}", self.next);
                self.next += 1;
                if !re.contains(&c) {
                    self.renamed.insert(c.clone(), name.into());
                    break c;
                }
            }
        } else {
            name.into()
        };
        self.all.entry(name.into()).or_default().push(inner.clone());
        inner
    }
}

fn char_len(b: &[u8], i: usize) -> usize {
    match b[i] {
        0..0xc0 => 1,
        0xc0..0xe0 => 2,
        0xe0..0xf0 => 3,
        _ => 4,
    }
}

/// Rewrites the escape at `i`, returning the position after it.
fn escape(re: &str, i: usize, names: &Names, out: &mut String) -> R<usize> {
    let b = re.as_bytes();
    let c = b[i + 1];
    let at = i + 2;
    let next = b.get(at).copied().unwrap_or(0);
    let hex = |k: usize| b.get(k).is_some_and(u8::is_ascii_hexdigit);
    let angle = |from: usize| re[from..].find('>').map(|n| from + n);
    match c {
        b'Q' => {
            let end = re[at..].find("\\E").map_or(re.len(), |n| at + n + 2);
            out.push_str(&re[i..end]);
            return Ok(end);
        }
        b'g' if next == b'<' => {
            if let Some(end) = angle(at + 1) {
                let name = &re[at + 1..end];
                let word = name.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic());
                if word && !re.contains(&format!("(?<{name}>")) {
                    return fail(format!("Regex failure: undefined name <{name}> reference"));
                }
            }
        }
        b'k' if next == b'<' => {
            if let Some(end) = angle(at + 1) {
                let name = &re[at + 1..end];
                if !name.is_empty() && !name.starts_with(|c: char| c == '-' || c.is_ascii_digit()) {
                    let Some(all) = names.all.get(name) else {
                        return fail(format!("Regex failure: undefined name <{name}> reference"));
                    };
                    // The most recent group of that name is tried first.
                    let refs: Vec<String> = all.iter().rev().map(|n| format!("\\k<{n}>")).collect();
                    out.push_str(&format!("(?:{})", refs.join("|")));
                    return Ok(end + 1);
                }
            }
        }
        b'x' if next != b'{' => {
            if !hex(at) {
                out.push('x');
                return Ok(at);
            }
            if !hex(at + 1) {
                out.push_str("\\x0");
                out.push(char::from(next));
                return Ok(at + 1);
            }
        }
        b'c' => {
            if at == b.len() {
                return fail("Regex failure: end pattern at control");
            }
            if next < 128 {
                out.push(char::from(if next == b'?' { 127 } else { next & 31 }));
                return Ok(at + 1);
            }
        }
        b'e' => {
            out.push_str("\\x1b");
            return Ok(at);
        }
        b'N' => {
            out.push_str("[^\\n]");
            return Ok(at);
        }
        b'O' => {
            out.push_str("(?s:.)");
            return Ok(at);
        }
        _ => {}
    }
    let quoted = matches!(next, b'<' | b'\'' | b'{');
    if b"hijlmoquvCEFHIJLMTUV".contains(&c)
        || (matches!(c, b'k' | b'g') && !quoted)
        || (matches!(c, b'p' | b'P') && next != b'{')
    {
        out.push(char::from(c));
        return Ok(at);
    }
    let end = i + 1 + char_len(b, i + 1);
    out.push_str(&re[i..end]);
    Ok(end)
}

/// jq's default `$` also matches before one final newline, which the engines spell `\Z`.
fn translate(
    re: &str,
    extended: bool,
    longest: bool,
    names: &mut Names,
    edges: &mut (Edge, Edge),
) -> R<String> {
    let b = re.as_bytes();
    let n = b.len();
    let mut out = String::with_capacity(n + 8);
    let mut stack = vec![];
    // Whether `(?m)` and `(?x)` are on.
    let mut mode = (false, extended);
    let mut class: Option<usize> = None;
    let mut i = 0;
    while i < n {
        let c = b[i];
        let one = i + char_len(b, i);
        if let Some(start) = class {
            let end = if c == b'\\' && i + 1 < n {
                i + 1 + char_len(b, i + 1)
            } else if c == b'[' && b.get(i + 1) == Some(&b':') {
                re[i + 2..].find(":]").map_or(n, |k| i + 2 + k + 2)
            } else {
                let head = i == start || (i == start + 1 && b[start] == b'^');
                if c == b']' && !head {
                    class = None;
                }
                one
            };
            out.push_str(&re[i..end]);
            i = end;
            continue;
        }
        match c {
            b'#' if mode.1 => {
                let end = re[i..].find('\n').map_or(n, |k| i + k + 1);
                out.push_str(&re[i..end]);
                i = end;
                continue;
            }
            b'\\' if i + 1 < n => {
                let e = b[i + 1];
                if matches!(e, b'y' | b'Y') && (i == 0 || i + 2 == n) {
                    let edge = if e == b'y' { Edge::Break } else { Edge::Join };
                    if i == 0 {
                        edges.0 = edge;
                    } else {
                        edges.1 = edge;
                    }
                    i += 2;
                } else {
                    i = escape(re, i, names, &mut out)?;
                }
                continue;
            }
            b'*' | b'+' | b'}' | b'?' if c != b'?' || (i > 0 && b[i - 1] != b'(') => {
                out.push(char::from(c));
                i += 1;
                while c == b'*' && b.get(i) == Some(&b'*') {
                    i += 1;
                }
                // The longest match ignores a preference for shorter runs.
                if longest && b.get(i) == Some(&b'?') {
                    i += 1;
                }
                continue;
            }
            b'[' => class = Some(i + 1),
            b'$' if !mode.0 => {
                out.push_str("\\Z");
                i += 1;
                continue;
            }
            b')' => mode = stack.pop().unwrap_or(mode),
            b'(' if b.get(i + 1) == Some(&b'?') => {
                let k = b.get(i + 2).copied().unwrap_or(0);
                if k == b'<' && b.get(i + 3).is_some_and(|c| !matches!(c, b'!' | b'=')) {
                    let end = re[i + 3..].find('>').map(|k| i + 3 + k);
                    if let Some(end) = end.filter(|e| *e > i + 3) {
                        let inner = names.declare(re, &re[i + 3..end]);
                        out.push_str(&format!("(?<{inner}>"));
                        stack.push(mode);
                        i = end + 1;
                        continue;
                    }
                }
                if k == b'#' {
                    let end = re[i..].find(')').map_or(n, |k| i + k + 1);
                    out.push_str(&re[i..end]);
                    i = end;
                    continue;
                }
                let body = &b[i + 2..];
                let len = body.iter().take_while(|c| b"imsuxUR-".contains(c)).count();
                let end = body.get(len).copied();
                if len > 0 && matches!(end, Some(b':' | b')')) {
                    let mut next = mode;
                    let mut on = true;
                    for c in &body[..len] {
                        match c {
                            b'-' => on = false,
                            b'm' => next.0 = on,
                            b'x' => next.1 = on,
                            _ => {}
                        }
                    }
                    if end == Some(b':') {
                        stack.push(mode);
                    }
                    mode = next;
                    let to = i + 2 + len + 1;
                    out.push_str(&re[i..to]);
                    i = to;
                    continue;
                }
                stack.push(mode);
            }
            b'(' => stack.push(mode),
            _ => {}
        }
        out.push_str(&re[i..one]);
        i = one;
    }
    Ok(out)
}

/// Oniguruma's wording for the parser's refusals.
fn failure(pattern: &str, why: &str) -> String {
    let detail = match why {
        "an unclosed character class" if pattern.ends_with("[]") => "empty char-class",
        "an unclosed character class" => "premature end of char-class",
        "a class range needs one scalar on each side, in order" => "empty range in char class",
        "a group needs `)`" | "a capture group name needs `>`" => {
            "end pattern with unmatched parenthesis"
        }
        "backreference to non-existent capture group" => "invalid backref number/name",
        "an unmatched `)`" => "unmatched close parenthesis",
        "a repetition has nothing before it to repeat" => {
            "target of repeat operator is not specified"
        }
        "a repetition bound ends before it starts" => "upper is smaller than lower in repeat range",
        "unknown POSIX character class" => "invalid POSIX bracket type",
        "an unknown group prefix is refused" if pattern.ends_with("(?") => "end pattern in group",
        "an unknown group prefix is refused" => "undefined group option",
        "an unknown escape" if pattern.ends_with('\\') => "end pattern at escape",
        w if w.ends_with("are flags here") => "end pattern in group",
        w => w,
    };
    format!("Regex failure: {detail}")
}

/// A pattern and its flags in the syntax of the engines.
pub struct Form {
    pub pattern: String,
    global: bool,
    skip_empty: bool,
    longest: bool,
    edges: (Edge, Edge),
    /// Private spellings of repeated group names.
    pub renamed: HashMap<String, String>,
}

pub fn re_form(re: &str, flags: &str) -> R<Form> {
    let mut prefix = String::new();
    let (mut global, mut skip_empty, mut longest, mut extended) = (false, false, false, false);
    for c in flags.chars() {
        match c {
            'g' => global = true,
            'n' => skip_empty = true,
            'l' => longest = true,
            's' => {}
            'i' => prefix.push_str("(?i)"),
            'm' | 'p' => prefix.push_str("(?s)"),
            'x' => {
                extended = true;
                prefix.push_str("(?x)");
            }
            _ => return fail(format!("{flags} is not a valid modifier string")),
        }
    }
    let mut names = Names::default();
    let mut edges = (Edge::Any, Edge::Any);
    let pattern = prefix + &translate(re, extended, longest, &mut names, &mut edges)?;
    Ok(Form {
        pattern,
        global,
        skip_empty,
        longest,
        edges,
        renamed: names.renamed,
    })
}

pub fn compile(re: &str, flags: &str) -> R<Plan> {
    let form = re_form(re, flags)?;
    let (pattern, longest) = (&form.pattern, form.longest);
    let build = |p: &str| Regex::new(p).map_err(|e| failure(p, &e.why));
    let re = build(pattern)?;
    let has_groups = matches!(&re, Regex::Fast(m) if !m.capture_names().is_empty());
    let end_at = if longest && has_groups {
        Some(build(&format!("(?:{pattern})\\z"))?)
    } else {
        None
    };
    let nonempty = if form.skip_empty {
        Some(build(&format!("\\A(?:{pattern})(?<=[\\s\\S])"))?)
    } else {
        None
    };
    Ok(Plan {
        re,
        nonempty,
        end_at,
        form,
    })
}

// ---- finding matches

fn span(c: &Caps, or: usize) -> (usize, usize) {
    c[0].map_or((or, or), |g| (g.lo, g.hi))
}

fn next_char(s: &str, at: usize) -> usize {
    s[at..]
        .chars()
        .next()
        .map_or(s.len() + 1, |c| at + c.len_utf8())
}

impl Plan {
    fn name(&self, i: usize) -> &str {
        let n = self.re.names().get(i).map_or("", String::as_str);
        self.form.renamed.get(n).map_or(n, String::as_str)
    }

    /// The match from `at` on. With `l` it is the longest one in the rest of the string, not at
    /// the first position that matches.
    fn find(&self, s: &str, at: usize, ceiling: Option<usize>) -> R<Option<Caps>> {
        let mut best: Option<Caps> = None;
        let mut width = 0;
        let mut start = at;
        while start <= s.len() {
            let Some(mut cap) = self.re.captures_at(s, start)? else {
                break;
            };
            let (lo, hi) = span(&cap, start);
            if lo < start {
                return fail("Regex failure: invalid match position");
            }
            // An empty first alternative must not hide a match that takes something.
            if lo == hi
                && lo < s.len()
                && let Some(alt) = &self.nonempty
                && let Some(mut found) = alt.captures_at(&s[lo..], 0)?
            {
                for g in found.iter_mut().flatten() {
                    (g.lo, g.hi) = (g.lo + lo, g.hi + lo);
                }
                cap = found;
            }
            if self.form.longest
                && let Regex::Fast(m) = &self.re
                && let Some(g) = heme_regex::find_at(m, s, lo)
                && g.lo == lo
                && g.hi > hi
                && s.is_char_boundary(g.hi)
            {
                if cap.len() == 1 {
                    cap[0] = Some(g);
                } else if let Some(end_at) = &self.end_at
                    && let Some(exact) = end_at.captures_at(&s[..g.hi], lo)?
                {
                    cap = exact;
                }
            }
            let (lo, hi) = span(&cap, start);
            let wanted = (hi > lo || !self.form.skip_empty)
                && at_edge(s, lo, self.form.edges.0)
                && at_edge(s, hi, self.form.edges.1);
            if wanted {
                if !self.form.longest {
                    return Ok(Some(cap));
                }
                if best.is_none() || hi - lo > width {
                    width = hi - lo;
                    best = Some(cap);
                }
                if ceiling.is_some_and(|c| width >= c) || width >= s.len() - lo {
                    break;
                }
            }
            start = next_char(s, lo);
            if self.form.longest && start <= s.len() && width >= s.len() - start {
                break;
            }
        }
        Ok(best)
    }

    /// jq resumes one byte after an empty match, so inside a multi-byte character the same
    /// empty match appears again. This answers which groups those echoes set.
    fn echo(&self, s: &str, lo: usize, next: usize) -> R<Option<Vec<bool>>> {
        if !at_edge(s, next, self.form.edges.0) || !at_edge(s, next, self.form.edges.1) {
            return Ok(None);
        }
        let probe = format!("{}\0", &s[lo..next]);
        let at = next - lo;
        let Some(hit) = self.re.captures_at(&probe, at)? else {
            return Ok(None);
        };
        let empty = span(&hit, at) == (at, at);
        Ok(empty.then(|| hit.iter().map(Option::is_some).collect()))
    }

    fn each(&self, s: &str, f: &mut dyn FnMut(&Caps) -> R) -> R {
        let (mut at, mut ceiling) = (0, None);
        while at <= s.len() {
            let Some(mut cap) = self.find(s, at, ceiling)? else {
                return Ok(());
            };
            let (lo, hi) = span(&cap, at);
            ceiling = Some(hi.saturating_sub(lo));
            if lo < hi {
                f(&cap)?;
                if !self.form.global {
                    return Ok(());
                }
                at = hi;
                continue;
            }
            for g in cap.iter_mut().flatten() {
                *g = Span { lo, hi: lo };
            }
            f(&cap)?;
            if !self.form.global {
                return Ok(());
            }
            at = next_char(s, lo);
            if at > lo + 1
                && at <= s.len()
                && !self.form.skip_empty
                && let Some(set) = self.echo(s, lo, at)?
            {
                let cap: Caps = set
                    .iter()
                    .map(|b| b.then_some(Span { lo: at, hi: at }))
                    .collect();
                for _ in lo + 1..at {
                    f(&cap)?;
                }
            }
        }
        Ok(())
    }
}

fn text(s: &str, g: Option<Span>) -> Value {
    g.map_or(Value::Null, |g| Value::from(&s[g.lo..g.hi]))
}

fn chars(s: &str) -> Value {
    Value::len(s.chars().count())
}

fn named(p: &Plan, s: &str, c: &Caps) -> Value {
    let mut o = Obj::new();
    for (i, g) in c[1..].iter().enumerate() {
        let n = p.name(i);
        if !n.is_empty() {
            o.set(n.into(), text(s, *g));
        }
    }
    Value::obj(o)
}

/// `base` is the last match's offset in bytes and in characters.
fn match_object(p: &Plan, s: &str, c: &Caps, base: &mut (usize, usize)) -> Value {
    let offset = |base: (usize, usize), at: usize| {
        if at < base.0 {
            s[..at].chars().count()
        } else {
            base.1 + s[base.0..at].chars().count()
        }
    };
    let (lo, hi) = span(c, base.0);
    *base = (lo, offset(*base, lo));
    let groups = c[1..].iter().enumerate().map(|(i, g)| {
        let n = p.name(i);
        let name = if n.is_empty() {
            Value::Null
        } else {
            Value::from(n)
        };
        let (at, len) = match g {
            None => (Value::Int(-1), Value::Int(0)),
            Some(g) => (Value::len(offset(*base, g.lo)), chars(&s[g.lo..g.hi])),
        };
        let mut o = vec![("offset".into(), at)];
        let string = ("string".into(), text(s, *g));
        let len = ("length".into(), len);
        // jq writes the two members the other way round for an empty group.
        if g.is_some_and(|g| g.lo < g.hi) {
            o.extend([len, string]);
        } else {
            o.extend([string, len]);
        }
        o.push(("name".into(), name));
        Value::obj(Obj::from_unique(o))
    });
    let groups = Value::arr(groups.collect());
    Value::obj(Obj::from_unique(vec![
        ("offset".into(), Value::len(base.1)),
        ("length".into(), chars(&s[lo..hi])),
        ("string".into(), text(s, c[0])),
        ("captures".into(), groups),
    ]))
}

impl Run {
    /// Runs one regex builtin over one pattern and one flags value.
    pub fn regex(
        &self,
        call: &Call,
        env: &Env,
        input: &Value,
        pattern: Value,
        flags: Option<Value>,
        out: Out,
    ) -> R {
        let op = call.op;
        let form = matches!(op, Op::Test | Op::Match | Op::Capture);
        let (pattern, flags) = match (pattern, flags) {
            (p @ Value::Str(_), None) => (p, Value::Null),
            (p, None) if form => {
                // `test(["a", "g"])` carries its flags in the array.
                let parts = match &p {
                    Value::Arr(a) if !a.is_empty() => a.clone(),
                    p => return fail(format!("{} not a string or array", p.kind())),
                };
                let f = parts.get(1).cloned().unwrap_or(Value::Null);
                (parts[0].clone(), f)
            }
            (p, f) => (p, f.unwrap_or(Value::Null)),
        };
        let flags = match op {
            Op::Scan => value::add(Value::from("g"), flags)?,
            Op::Splits | Op::Split | Op::Gsub => value::add(flags, Value::from("g"))?,
            _ => flags,
        };
        let Value::Str(s) = input else {
            let what = input.describe();
            return fail(format!("{what} cannot be matched, as it is not a string"));
        };
        let Value::Str(re) = &pattern else {
            return fail(format!("{} is not a string", pattern.describe()));
        };
        let flags = match &flags {
            Value::Null => String::new(),
            Value::Str(f) => f.to_string(),
            f => return fail(format!("{} is not a string", f.describe())),
        };
        let hit = self.regexes.borrow_mut().take(re, &flags);
        let entry = match hit {
            Some(e) => e,
            None => Entry {
                plan: Rc::new(compile(re, &flags)?),
                pattern: re.clone(),
                flags,
            },
        };
        let plan = entry.plan.clone();
        self.regexes.borrow_mut().put(entry);
        self.apply(op, call.replace, env, &plan, s, out)
    }

    fn apply(&self, op: Op, replace: Option<u32>, env: &Env, plan: &Plan, s: &JStr, out: Out) -> R {
        let mut prev = 0;
        match op {
            Op::Test => {
                let plain = !plan.form.skip_empty && plan.form.edges == (Edge::Any, Edge::Any);
                let hit = if plain {
                    plan.re.is_match(s)
                } else {
                    plan.find(s, 0, None)?.is_some()
                };
                out(Value::Bool(hit))
            }
            Op::Split | Op::Splits => {
                let mut parts = vec![];
                plan.each(s, &mut |c| {
                    let (lo, hi) = span(c, prev);
                    let part = Value::from(&s[prev.min(lo)..lo]);
                    prev = hi;
                    if op == Op::Splits {
                        return out(part);
                    }
                    parts.push(part);
                    Ok(())
                })?;
                let rest = Value::from(&s[prev..]);
                if op == Op::Splits {
                    return out(rest);
                }
                parts.push(rest);
                out(Value::arr(parts))
            }
            Op::Sub | Op::Gsub => {
                let Some(filter) = replace else {
                    return Ok(());
                };
                // The n-th output of each replacement extends the n-th result.
                let mut results: Vec<JStr> = vec![];
                plan.each(s, &mut |c| {
                    let (lo, hi) = span(c, prev);
                    let gap = &s[prev.min(lo)..lo];
                    let made = self.collect(filter, env, named(plan, s, c))?;
                    for (i, v) in made.iter().enumerate() {
                        if i == results.len() {
                            results.push(JStr::new(""));
                        }
                        results[i].push_str(gap);
                        match v {
                            Value::Str(t) => results[i].push_str(t),
                            Value::Null => {}
                            v => return Err(arith_err(&Value::from(gap), v, "added").into()),
                        }
                    }
                    prev = hi;
                    Ok(())
                })?;
                if results.is_empty() {
                    return out(Value::Str(s.clone()));
                }
                for mut r in results {
                    r.push_str(&s[prev..]);
                    out(Value::Str(r))?;
                }
                Ok(())
            }
            _ => {
                let mut base = (0, 0);
                plan.each(s, &mut |c| {
                    out(match op {
                        Op::Capture => named(plan, s, c),
                        Op::Scan if c.len() == 1 => text(s, c[0]),
                        Op::Scan => Value::arr(c[1..].iter().map(|g| text(s, *g)).collect()),
                        _ => match_object(plan, s, c, &mut base),
                    })
                })
            }
        }
    }
}
