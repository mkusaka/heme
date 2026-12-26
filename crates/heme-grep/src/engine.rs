//! Turns the query options into a compiled matcher, and finds matching lines and spans with it.
use crate::cli::{Mode, Options, RegexEngine};
use crate::regex::backtrack::{Backtrack, LimitExceeded};
use crate::regex::dfa::{Dfa, Haystack};
use crate::regex::dialect;
use crate::regex::parse::{self, Bound, Flags, Part, Refused, Res, Tree};
use crate::regex::sets::Set;
use memchr::memchr;
use std::collections::HashMap;

pub const NL: u8 = b'\n';

pub type Span = (usize, usize);

/// Which searcher the reference implementation would pick; a few output rules depend on it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Literal,
    Literals,
    Regex,
    Pcre,
}

enum Matcher {
    Nothing,
    Dfa(Dfa),
    Back(Box<Backtrack>),
}

pub struct Engine {
    pub kind: Kind,
    m: Matcher,
    /// An empty literal is among the patterns, so every line matches.
    has_empty: bool,
    hay: Haystack,
    names: HashMap<String, usize>,
}

#[derive(Clone, Debug)]
pub struct LineMatch {
    pub number: u64,
    pub start: usize,
    pub full_end: usize,
    pub spans: Vec<Span>,
}

pub fn has_byte(s: &str, b: u8) -> bool {
    memchr(b, s.as_bytes()).is_some()
}

pub fn needs_regex(q: &str) -> bool {
    q.bytes().any(is_meta)
}

fn is_meta(b: u8) -> bool {
    b"^$.*+?()[]{}|\\".contains(&b)
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        if c.is_ascii() && is_meta(c as u8) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn combine(patterns: &[String]) -> String {
    let parts: Vec<String> = patterns.iter().map(|p| format!("(?:{p})")).collect();
    parts.join("|")
}

fn assemble(patterns: &[String], o: &Options) -> String {
    let escaped: Vec<String>;
    let pats = if o.fixed {
        escaped = patterns.iter().map(|p| escape(p)).collect();
        &escaped
    } else {
        patterns
    };
    let body = if pats.len() == 1 {
        pats[0].clone()
    } else {
        combine(pats)
    };
    if o.line_regexp {
        format!("^(?:{body})$")
    } else {
        body
    }
}

fn parse_default(q: &str, o: &Options) -> Res<Tree> {
    parse::parse(q, Flags::new(!o.no_unicode))
}

fn parse_plain(q: &str) -> Res<Tree> {
    parse::parse(q, Flags::new(true))
}

fn routes_to_pcre(p: &str, engine: RegexEngine) -> bool {
    match engine {
        RegexEngine::Default => false,
        RegexEngine::Auto => dialect::needs_pcre(p),
        RegexEngine::Pcre2 => dialect::pcre_only_semantics(p),
    }
}

/// Smart case: whether a pattern has an uppercase literal.
pub fn has_upper(p: &str, o: &Options) -> bool {
    if !o.fixed {
        if o.engine == RegexEngine::Pcre2 {
            return dialect::has_upper_pcre(p);
        }
        if needs_regex(p) {
            return match parse_plain(p) {
                Ok(t) => t.has_upper || dialect::has_upper_regex(p),
                Err(_) if o.engine == RegexEngine::Auto && dialect::needs_pcre(p) => {
                    dialect::has_upper_pcre(p)
                }
                Err(_) => true,
            };
        }
    }
    dialect::has_upper_plain(p)
}

fn reject_newline(p: &str, o: &Options) -> Res<()> {
    let (nl, cr) = if o.fixed || !needs_regex(p) {
        (memchr(NL, p.as_bytes()), memchr(b'\r', p.as_bytes()))
    } else if routes_to_pcre(p, o.engine) {
        dialect::literal_breaks(p)
    } else {
        match parse_plain(p) {
            Ok(t) => (t.newline_at, t.cr_at),
            Err(e) if o.engine == RegexEngine::Default => return Err(e),
            Err(_) => dialect::literal_breaks(p),
        }
    };
    let fail = |at: usize, what: &str| {
        Err(Refused {
            from: at,
            to: at + 1,
            why: format!("the literal \"{what}\" is not allowed in a pattern"),
        })
    };
    if let Some(at) = nl {
        return fail(at, "\\n");
    }
    match cr {
        Some(at) if o.crlf => fail(at, "\\r"),
        _ => Ok(()),
    }
}

fn nul_at(p: &str, fixed: bool) -> Option<usize> {
    if fixed || !needs_regex(p) {
        memchr(0, p.as_bytes())
    } else {
        parse_plain(p).ok()?.nul_at
    }
}

fn reject_nul(patterns: &[String], o: &Options) -> Res<()> {
    match patterns.iter().find_map(|p| nul_at(p, o.fixed)) {
        Some(at) => Err(Refused {
            from: at,
            to: at + 1,
            why: "the literal \"\\0\" is not allowed in a regex".into(),
        }),
        None => Ok(()),
    }
}

fn has_text_anchor(o: &Options) -> bool {
    !o.fixed
        && o.patterns.iter().any(|p| {
            (p.contains(r"\A") || p.contains(r"\z") || p.contains("(?"))
                && parse_default(&format!("(?m){p}"), o).is_ok_and(|t| {
                    t.parts
                        .iter()
                        .any(|p| matches!(p, Part::AtStart | Part::AtEnd))
                })
        })
}

/// Whether the search would run line by line in ripgrep's fast mode, whose `-A` tail after a spent
/// `-m` budget still recognizes matches.
pub fn line_extends_after_matches(o: &Options) -> bool {
    match o.engine {
        RegexEngine::Pcre2 => return false,
        RegexEngine::Auto => {
            let uses = |p: &String| {
                (!o.fixed && dialect::needs_pcre(p))
                    || (o.null_data && nul_at(p, o.fixed).is_some())
            };
            if o.patterns.iter().any(uses) {
                return false;
            }
        }
        RegexEngine::Default => {}
    }
    o.null_data || !has_text_anchor(o)
}

pub fn extends_after_matches(o: &Options) -> bool {
    o.multiline || o.multiline_requested || line_extends_after_matches(o)
}

/// Whether `pat` has an unescaped `^`, `$` or `.` outside character classes.
fn has_crlf_meta(pat: &str) -> bool {
    let p = pat.as_bytes();
    let (mut depth, mut first, mut i) = (0, false, 0);
    while i < p.len() {
        match p[i] {
            b'\\' => {
                i += 1;
                first = false;
            }
            b'[' => {
                if depth > 0
                    && let Some(k @ (b':' | b'.' | b'=')) = p.get(i + 1)
                    && let Some(e) = pat[i + 2..].find(&format!("{}]", *k as char))
                {
                    i += e + 4;
                    first = false;
                    continue;
                }
                depth += 1;
                first = true;
                if p.get(i + 1) == Some(&b'^') {
                    i += 1;
                }
            }
            b']' if depth > 0 && !first => depth -= 1,
            b'^' | b'$' | b'.' if depth == 0 => return true,
            _ => first = false,
        }
        i += 1;
    }
    false
}

/// Whether a `-U` search can run as an ordinary line search.
fn allows_line_mode(o: &Options) -> bool {
    if o.engine == RegexEngine::Pcre2 || o.line_regexp {
        return false;
    }
    if o.fixed {
        return !o
            .patterns
            .iter()
            .any(|p| has_byte(p, NL) || (o.crlf && (p.is_empty() || has_byte(p, b'\r'))));
    }
    if o.patterns.iter().any(|p| dialect::needs_pcre(p)) {
        return false;
    }
    let body = if o.patterns.len() == 1 {
        o.patterns[0].clone()
    } else {
        combine(&o.patterns)
    };
    let flags = Flags {
        icase: o.ignore_case,
        multiline: true,
        dotall: o.multiline_dotall,
        ..Flags::new(true)
    };
    let Ok(mut tree) = parse::parse(&body, flags) else {
        return false;
    };
    if o.crlf && o.patterns.iter().any(|p| has_crlf_meta(p)) {
        match parse::parse_pcre(
            &body,
            Flags {
                crlf: true,
                ..flags
            },
        ) {
            Ok(t) => tree = t,
            Err(_) => return false,
        }
    }
    tree.parts.iter().all(|p| match p {
        Part::AtStart
        | Part::AtEnd
        | Part::LineStart(_)
        | Part::LineEnd(_)
        | Part::Not { .. }
        | Part::EndTextOptNl(_)
        | Part::StartSearch
        | Part::Look { .. }
        | Part::Backref { .. }
        | Part::Grapheme { .. } => false,
        Part::Sym(s) => {
            let s = &tree.sets[*s];
            !(s.contains(10) || (o.crlf && s.contains(13)))
        }
        _ => true,
    })
}

/// Settles `-U` once, after the engine is built: a pattern that cannot cross a line runs as a line
/// search, and `--null-data` records replace it.
pub fn normalize_multiline(o: &mut Options) {
    if !o.multiline {
        return;
    }
    if o.null_data {
        o.multiline_requested = true;
        if o.mode == Mode::Count && !line_extends_after_matches(o) {
            o.mode = Mode::CountMatches;
        }
    } else if !(o.mode == Mode::Files || o.patterns.is_empty() || allows_line_mode(o)) {
        return;
    }
    o.multiline = false;
    o.multiline_dotall = false;
}

/// Wraps the tree in half word boundaries, which is what `-w` means.
fn wrap_word(t: &mut Tree, unicode: bool) {
    let word = if unicode {
        crate::regex::sets::class(r"\w").unwrap_or_default()
    } else {
        crate::regex::sets::ascii_word()
    };
    t.sets.push(word);
    let set = t.sets.len() - 1;
    let mut push = |p| {
        t.parts.push(p);
        t.parts.len() - 1
    };
    let bound = |kind| Part::WordBound { set, unicode, kind };
    let (a, b) = (push(bound(Bound::StartHalf)), push(bound(Bound::EndHalf)));
    t.root = push(Part::Series(vec![a, t.root, b]));
}

/// A tree matching any of `needles` literally, in order of preference.
fn literal_tree(needles: &[&str], fold: bool, unicode: bool) -> Tree {
    let mut t = Tree {
        root: 0,
        parts: vec![],
        sets: vec![],
        captures: 0,
        names: HashMap::new(),
        has_upper: false,
        newline_at: None,
        cr_at: None,
        nul_at: None,
        group_bodies: vec![],
        look_top_alts: vec![],
        unicode_at_end: unicode,
    };
    let mut syms: HashMap<char, usize> = HashMap::new();
    let mut arms = vec![];
    for n in needles {
        let mut kids = vec![];
        for c in n.chars() {
            let id = *syms.entry(c).or_insert_with(|| {
                let s = Set::one(c as u32);
                t.sets.push(match (fold, unicode) {
                    (false, _) => s,
                    (true, true) => s.fold_unicode(),
                    (true, false) => s.fold_ascii(),
                });
                t.parts.push(Part::Sym(t.sets.len() - 1));
                t.parts.len() - 1
            });
            kids.push(id);
        }
        t.parts.push(Part::Series(kids));
        arms.push(t.parts.len() - 1);
    }
    t.root = if arms.len() == 1 {
        arms[0]
    } else {
        t.parts.push(Part::Choice(arms));
        t.parts.len() - 1
    };
    t
}

impl Engine {
    pub fn new(opts: &Options) -> Res<Engine> {
        if opts.mode == Mode::Files || opts.patterns.is_empty() {
            return Ok(Engine {
                kind: Kind::Literals,
                m: Matcher::Nothing,
                has_empty: false,
                hay: Haystack::Lines,
                names: HashMap::new(),
            });
        }
        let mut o = opts.clone();
        if o.null_data {
            o.multiline |= o.multiline_requested;
            o.crlf = false;
        }
        if !o.multiline {
            return compile_lines(&o, true);
        }
        if !o.null_data && allows_line_mode(&o) {
            o.multiline = false;
            o.multiline_dotall = false;
            return compile_lines(&o, false);
        }
        compile_multiline(&o)
    }

    fn from_tree(mut t: Tree, kind: Kind, text_len: usize, o: &Options) -> Res<Engine> {
        let hay = if o.multiline || o.null_data {
            Haystack::Whole
        } else {
            Haystack::Lines
        };
        if o.word && kind != Kind::Pcre {
            wrap_word(&mut t, !o.no_unicode);
        }
        let m = match (kind != Kind::Pcre).then(|| Dfa::new(&t, hay)).flatten() {
            Some(d) => Matcher::Dfa(d),
            None => Matcher::Back(Box::new(Backtrack::new(&t, text_len)?)),
        };
        Ok(Engine {
            kind,
            m,
            has_empty: false,
            hay,
            names: t.names,
        })
    }

    fn literals(needles: &[&str], has_empty: bool, single: bool, o: &Options) -> Res<Engine> {
        let kind = if single {
            Kind::Literal
        } else {
            Kind::Literals
        };
        if needles.is_empty() {
            return Ok(Engine {
                kind,
                m: Matcher::Nothing,
                has_empty: has_empty && !o.word,
                hay: if o.null_data {
                    Haystack::Whole
                } else {
                    Haystack::Lines
                },
                names: HashMap::new(),
            });
        }
        let t = literal_tree(needles, o.ignore_case, !o.no_unicode);
        let mut e = Engine::from_tree(t, kind, 0, o)?;
        e.has_empty = has_empty && !o.word;
        Ok(e)
    }

    fn regex(q: &str, fold: bool, o: &Options, pcre_src: &str) -> Res<Engine> {
        // Offsets in refusals index `q`, so folding is a starting flag rather than a prefix.
        let flags = Flags {
            icase: fold,
            multiline: o.multiline,
            dotall: o.multiline && o.multiline_dotall,
            ..Flags::new(!o.no_unicode)
        };
        match parse::parse(q, flags) {
            Ok(t) => Engine::from_tree(t, Kind::Regex, q.len(), o),
            Err(e) if o.engine == RegexEngine::Default && !o.fixed => Err(e),
            Err(_) => Engine::pcre(pcre_src, fold, o),
        }
    }

    fn pcre(raw: &str, fold: bool, o: &Options) -> Res<Engine> {
        let mut shaped = if o.word {
            format!("(?<!\\w)(?:{raw})(?!\\w)")
        } else {
            raw.to_string()
        };
        if o.no_unicode {
            shaped = format!("(?-u){shaped}");
        }
        let flags = Flags {
            icase: fold,
            multiline: o.multiline || o.crlf,
            dotall: o.multiline && o.multiline_dotall,
            crlf: o.crlf,
            ..Flags::new(true)
        };
        let t = parse::parse_pcre(&shaped, flags)?;
        Engine::from_tree(t, Kind::Pcre, shaped.len(), o)
    }

    /// Every match span in `hay`, with ripgrep's rule for empty matches: one that touches the end
    /// of the previous match is dropped, and the search resumes one byte later.
    pub fn spans(&self, hay: &[u8]) -> Result<Vec<Span>, LimitExceeded> {
        let mut out = vec![];
        self.each_span(hay, |s| out.push(s), |_| {})?;
        Ok(out)
    }

    /// Calls `found` for each match and `touching` for each empty match dropped because it touches
    /// the end of the previous one.
    pub fn each_span(
        &self,
        hay: &[u8],
        mut found: impl FnMut(Span),
        mut touching: impl FnMut(usize),
    ) -> Result<(), LimitExceeded> {
        let mut at = 0;
        let mut last_end = None;
        while at <= hay.len() {
            let Some((lo, hi)) = self.find(hay, at)? else {
                break;
            };
            if lo == hi && last_end == Some(lo) {
                touching(lo);
                at += 1;
                continue;
            }
            found((lo, hi));
            if lo < hi {
                last_end = Some(hi);
                at = if hi > at { hi } else { at + 1 };
            } else {
                at = hi.max(at) + 1;
            }
        }
        Ok(())
    }

    /// Whether the pattern can match the empty string at `at`; unknown for the backtracker.
    pub fn matches_empty_at(&self, hay: &[u8], at: usize) -> bool {
        matches!(&self.m, Matcher::Dfa(d) if d.matches_empty_at(hay, at))
    }

    /// The leftmost match at or after `at`.
    pub fn find(&self, hay: &[u8], at: usize) -> Result<Option<Span>, LimitExceeded> {
        let found = match &self.m {
            Matcher::Nothing => None,
            Matcher::Dfa(d) => d.find(hay, at),
            Matcher::Back(b) => b.find(hay, at)?.map(|(lo, hi)| (lo, hi.max(lo))),
        };
        if self.has_empty && found.is_none_or(|(lo, _)| lo > at) {
            return Ok((at <= hay.len()).then_some((at, at)));
        }
        Ok(found)
    }

    fn is_match(&self, hay: &[u8]) -> Result<bool, LimitExceeded> {
        Ok(self.has_empty
            || match &self.m {
                Matcher::Nothing => false,
                Matcher::Dfa(d) => d.find_end(hay, 0).is_some(),
                Matcher::Back(b) => b.find(hay, 0)?.is_some(),
            })
    }

    /// The next line at or after `at` (a line start) with a match: its start, text end and end.
    pub fn next_line(
        &self,
        data: &[u8],
        mut at: usize,
        crlf: bool,
    ) -> Result<Option<(usize, usize, usize)>, LimitExceeded> {
        // `--crlf` hides the final `\r` from everything but plain literals, so a candidate still has
        // to be checked on its line.
        let trim = crlf && (self.has_empty || matches!(self.kind, Kind::Regex | Kind::Pcre));
        while at < data.len() {
            let mut start = at;
            let mut exact = false;
            if !self.has_empty {
                match &self.m {
                    Matcher::Nothing => return Ok(None),
                    Matcher::Dfa(d) if self.hay == Haystack::Lines => {
                        let Some(end) = d.find_end(data, at) else {
                            return Ok(None);
                        };
                        // A match ends on the line it starts on.
                        start = line_begin(data, end).max(at);
                        if start >= data.len() {
                            return Ok(None);
                        }
                        exact = !trim;
                    }
                    Matcher::Back(b) => {
                        if let Some(lit) = b.required().filter(|l| !l.needle().contains(&NL)) {
                            let Some(k) = lit.find(&data[at..]) else {
                                return Ok(None);
                            };
                            start = line_begin(data, at + k);
                        }
                    }
                    _ => {}
                }
            }
            let nl = memchr(NL, &data[start..]).map_or(data.len(), |k| start + k);
            let full_end = (nl + 1).min(data.len());
            let text_end = text_end(data, start, nl, trim);
            if exact || self.is_match(&data[start..text_end])? {
                return Ok(Some((start, text_end, full_end)));
            }
            at = full_end;
        }
        Ok(None)
    }

    /// Spans printed for one matching line. An empty match at the end of an unterminated last line
    /// is dropped, although the line still counts as matching.
    pub fn line_spans(&self, body: &[u8], has_nl: bool) -> Result<Vec<Span>, LimitExceeded> {
        let mut spans = self.spans(body)?;
        let end = (body.len(), body.len());
        let keep = has_nl || (self.kind == Kind::Pcre && body.is_empty());
        if !keep && spans.last() == Some(&end) {
            spans.pop();
        }
        Ok(spans)
    }

    /// Scans whole lines of `data`, stopping after `limit` matching lines.
    pub fn scan(
        &self,
        data: &[u8],
        limit: Option<u64>,
        want_spans: bool,
        crlf: bool,
    ) -> Result<Vec<LineMatch>, LimitExceeded> {
        let mut out = vec![];
        let (mut at, mut number, mut counted) = (0, 1, 0);
        while limit.is_none_or(|n| (out.len() as u64) < n) {
            let Some((start, text_end, full_end)) = self.next_line(data, at, crlf)? else {
                break;
            };
            number += count_byte(NL, &data[counted..start]);
            counted = start;
            let spans = if want_spans {
                let has_nl = data[full_end - 1] == NL;
                self.line_spans(&data[start..text_end], has_nl)?
            } else {
                vec![]
            };
            out.push(LineMatch {
                number,
                start,
                full_end,
                spans,
            });
            at = full_end;
        }
        Ok(out)
    }

    /// Counts matching lines without collecting them.
    pub fn count(&self, data: &[u8], limit: Option<u64>, crlf: bool) -> Result<u64, LimitExceeded> {
        let (mut n, mut at) = (0, 0);
        while limit.is_none_or(|l| n < l) {
            let Some((_, _, end)) = self.next_line(data, at, crlf)? else {
                break;
            };
            n += 1;
            at = end;
        }
        Ok(n)
    }

    fn captures_at(&self, hay: &[u8], at: usize) -> Option<Vec<Option<Span>>> {
        match &self.m {
            Matcher::Nothing => None,
            Matcher::Dfa(d) => d.captures(hay, at),
            // A match limit here follows a successful match, so the groups are just left empty.
            Matcher::Back(b) => b.captures(hay, at).ok().flatten(),
        }
    }

    fn captures_for(&self, hay: &[u8], span: Span) -> Option<Vec<Option<Span>>> {
        let same = |c: &Vec<Option<Span>>| c[0].is_some_and(|(lo, hi)| (lo, hi.max(lo)) == span);
        if let Some(c) = self.captures_at(hay, span.0).filter(same) {
            return Some(c);
        }
        // After `\K` the reported start is past the real one, so replay from the beginning.
        let mut at = 0;
        while at <= span.0 {
            let c = self.captures_at(hay, at)?;
            if same(&c) {
                return Some(c);
            }
            let (lo, hi) = c[0]?;
            at = if hi > at && hi > lo { hi } else { at + 1 };
        }
        None
    }

    /// Appends the `-r` template `tpl` expanded for the match `span` of `hay`.
    pub fn expand(&self, tpl: &str, hay: &[u8], span: Span, out: &mut Vec<u8>) {
        let mut caps: Option<Option<Vec<Option<Span>>>> = None;
        let mut push = |key: &str, out: &mut Vec<u8>| {
            let idx = if key.bytes().all(|b| b.is_ascii_digit()) {
                key.parse::<usize>().ok()
            } else {
                self.names.get(key).copied()
            };
            match idx {
                // A span can include a record's final newline, which `hay` then lacks.
                Some(0) => out.extend_from_slice(hay.get(span.0..span.1).unwrap_or_default()),
                Some(i) => {
                    let caps = caps.get_or_insert_with(|| self.captures_for(hay, span));
                    if let Some(Some((lo, hi))) = caps.as_ref().and_then(|c| c.get(i)) {
                        out.extend_from_slice(&hay[*lo..*hi]);
                    }
                }
                None => {}
            }
        };
        let is_ident = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
        let mut rest = tpl;
        while let Some(k) = rest.find('$') {
            out.extend_from_slice(&rest.as_bytes()[..k]);
            rest = &rest[k + 1..];
            let ident = |s: &str| s.bytes().take_while(is_ident).count();
            if let Some(r) = rest.strip_prefix('$') {
                out.push(b'$');
                rest = r;
                continue;
            }
            if let Some(r) = rest.strip_prefix('{') {
                let n = ident(r);
                if n > 0 && r[n..].starts_with('}') {
                    push(&r[..n], out);
                    rest = &r[n + 1..];
                    continue;
                }
            }
            let n = ident(rest);
            if n > 0 {
                push(&rest[..n], out);
                rest = &rest[n..];
            } else {
                out.push(b'$');
            }
        }
        out.extend_from_slice(rest.as_bytes());
    }
}

fn compile_lines(o: &Options, check_nl: bool) -> Res<Engine> {
    let pats = &o.patterns;
    if check_nl && !o.null_data {
        for p in pats {
            reject_newline(p, o)?;
        }
    }
    let pcre2 = o.engine == RegexEngine::Pcre2;
    if (!o.fixed && pats.iter().any(|p| routes_to_pcre(p, o.engine))) || (pcre2 && o.word) {
        return Engine::pcre(&assemble(pats, o), o.ignore_case, o);
    }
    if o.null_data && o.engine == RegexEngine::Default {
        reject_nul(pats, o)?;
    }
    if o.crlf && (o.line_regexp || (!o.fixed && pats.iter().any(|p| has_crlf_meta(p)))) {
        if !o.fixed && o.engine == RegexEngine::Default {
            for p in pats {
                parse_default(p, o)?;
            }
        }
        return Engine::pcre(&assemble(pats, o), o.ignore_case, o);
    }
    if o.line_regexp {
        let q = assemble(pats, o);
        return Engine::regex(&q, o.ignore_case, o, &q);
    }
    let byte_word = o.word && o.no_unicode;
    if let [raw] = &pats[..] {
        if raw.is_empty() && o.word {
            return Engine::regex("", o.ignore_case, o, "");
        }
        if (o.fixed || !needs_regex(raw)) && !byte_word {
            let needles: &[&str] = if raw.is_empty() { &[] } else { &[raw] };
            return Engine::literals(needles, raw.is_empty(), true, o);
        }
        if o.fixed {
            let q = escape(raw);
            return Engine::regex(&q, o.ignore_case, o, &q);
        }
        let (q, fold) = match raw.strip_prefix("(?i)") {
            Some(q) if !q.is_empty() => (q, true),
            _ => (raw.as_str(), o.ignore_case),
        };
        if o.replace.is_none()
            && !byte_word
            && let Some((alts, fold)) = literal_alternation(q, fold)
        {
            return Engine::literals(&alts, false, alts.len() == 1, o_fold(o, fold).as_ref());
        }
        return Engine::regex(q, fold, o, q);
    }
    let all_literal = o.fixed || !pats.iter().any(|p| needs_regex(p));
    let any_empty = pats.iter().any(String::is_empty);
    let record_newline = o.null_data && pats.iter().any(|p| has_byte(p, NL));
    if all_literal && !record_newline && !(o.word && any_empty) && !byte_word && o.replace.is_none()
    {
        // Patterns after an empty one can never win, because the empty one always matches first.
        let needles: Vec<&str> = pats
            .iter()
            .map(String::as_str)
            .take_while(|p| !p.is_empty())
            .collect();
        return Engine::literals(&needles, any_empty, needles.len() == 1 && !any_empty, o);
    }
    let escaped: Vec<String>;
    let q = if o.fixed {
        escaped = pats.iter().map(|p| escape(p)).collect();
        combine(&escaped)
    } else {
        combine(pats)
    };
    Engine::regex(&q, o.ignore_case, o, &q)
}

fn o_fold(o: &Options, fold: bool) -> std::borrow::Cow<'_, Options> {
    if o.ignore_case == fold {
        return std::borrow::Cow::Borrowed(o);
    }
    std::borrow::Cow::Owned(Options {
        ignore_case: fold,
        ..o.clone()
    })
}

/// `a|b|c` made only of plain characters, possibly inside one redundant pair of parentheses.
fn literal_alternation(q: &str, fold: bool) -> Option<(Vec<&str>, bool)> {
    let mut inner = q;
    loop {
        let body = inner
            .strip_prefix("(?:")
            .or_else(|| inner.strip_prefix('(').filter(|b| !b.starts_with('?')));
        match body.and_then(|b| b.strip_suffix(')')) {
            Some(b) if !b.contains(['(', ')', '\\', '[']) => inner = b,
            _ => break,
        }
    }
    let (inner, fold) = match inner.strip_prefix("(?i)") {
        Some(b) if !b.is_empty() => (b, true),
        _ => (inner, fold),
    };
    let alts: Vec<&str> = inner.split('|').collect();
    let plain = |a: &&str| !a.is_empty() && !needs_regex(a) && !has_byte(a, NL);
    (alts.len() <= 512 && alts.iter().all(plain)).then_some((alts, fold))
}

fn compile_multiline(o: &Options) -> Res<Engine> {
    let pats = &o.patterns;
    let default = o.engine == RegexEngine::Default;
    if (!o.fixed && pats.iter().any(|p| routes_to_pcre(p, o.engine)))
        || (o.engine == RegexEngine::Pcre2 && o.word)
    {
        return Engine::pcre(&assemble(pats, o), o.ignore_case, o);
    }
    if o.null_data && default {
        reject_nul(pats, o)?;
    }
    if let ([p], true) = (&pats[..], o.fixed)
        && !p.is_empty()
        && !o.word
        && !o.line_regexp
        && o.replace.is_none()
    {
        return Engine::literals(&[p], false, true, o);
    }
    let body = assemble(pats, o);
    if o.crlf && (o.line_regexp || (!o.fixed && has_crlf_meta(&body))) {
        if !o.fixed && default {
            parse_default(&body, o)?;
        }
        return Engine::pcre(&body, o.ignore_case, o);
    }
    // The reference prefixes the flags to the pattern, and its offsets count that prefix.
    let shift = if o.multiline_dotall { 5 } else { 4 };
    Engine::regex(&body, o.ignore_case, o, &body).map_err(|e| {
        if o.fixed || default {
            Refused {
                from: e.from + shift,
                to: e.to + shift,
                why: e.why,
            }
        } else {
            e
        }
    })
}

/// The start of the line holding byte `at`.
pub fn line_begin(data: &[u8], at: usize) -> usize {
    memchr::memrchr(NL, &data[..at]).map_or(0, |k| k + 1)
}

fn text_end(data: &[u8], start: usize, end: usize, crlf: bool) -> usize {
    if crlf && end > start && data[end - 1] == b'\r' {
        end - 1
    } else {
        end
    }
}

pub fn count_byte(b: u8, data: &[u8]) -> u64 {
    memchr::memchr_iter(b, data).count() as u64
}
