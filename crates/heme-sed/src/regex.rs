//! Compiled patterns: the cheapest engine that answers each one exactly, and the search itself.
//! Matches are POSIX leftmost-longest.
use crate::err::{Res, SedError};
use crate::needle::Needle;
use crate::translate::{
    ByteSet, Dialect, Flags, Pair, detect_anchored_class, detect_class_plus,
    detect_fixed_single_cap, detect_pivot_pair, detect_prefixed_range, probe_literal, translate,
};
use heme_regex::{
    BudgetMode, Captures, CompileOptions, MatchLimitExceeded, Matcher, Parsed, PatternInfo,
    PcreMatcher, PcreOptions, PcreScratch, Pike, PikeWork, Prefilter, Scratch, captures_bytes,
    compile_pcre_with, parse_runtime, pike_from_parsed,
};
use memchr::memmem;

pub use heme_regex::Span;

const INVALID: &str = "Invalid regular expression";

/// A replacement can only name `\0`..`\9`.
pub type Caps = [Option<Span>; 10];

/// The general engine: a DFA for the span and a Pike VM for the groups.
struct Automaton {
    matcher: Matcher,
    scratch: Scratch,
    pike: Pike,
    work: PikeWork,
    /// The same pattern with `\z` behind it. The Pike VM prefers the first alternative, so when
    /// the longest match is another one its groups are found inside that match.
    pike_end: Option<(Pike, PikeWork)>,
    /// Every match starts at the start of the text.
    anchored: bool,
    /// For `LIT(...)LIT`, the lengths of the literals around the only group.
    cap1_wrap: Option<(usize, usize)>,
}

/// `LIT[a-b]+`, where the literal decides the start.
struct Prefixed {
    literal: memmem::Finder<'static>,
    lo: u8,
    span: u8,
    grouped: bool,
}

enum Engine {
    Literal(Box<memmem::Finder<'static>>),
    /// A literal without regard to ASCII case.
    Folded(Box<Needle>, usize),
    /// One or more bytes of a set, as the given group.
    Run(ByteSet, usize),
    Pair(Box<Pair>),
    Prefixed(Box<Prefixed>),
    AnchorStart,
    AnchorEnd,
    Automaton(Box<Automaton>),
    /// Backreferences.
    Pcre(Box<(PcreMatcher, PcreScratch)>),
}

/// The variant of a regex that searches whole blocks of lines. Its matches are exactly the
/// matches within each line.
enum Block {
    /// A match may depend on more than its line.
    Never,
    /// The regex itself already works.
    Same,
    /// The pattern in multi-line mode, compiled when first needed.
    Pending(Vec<u8>, Dialect, Flags),
    Ready(Box<Regex>),
}

/// What the whole-buffer plans need to know about a pattern.
#[derive(Default)]
pub struct Shape {
    /// The pattern is this literal, up to ASCII case when `icase` is set.
    pub literal: Option<Vec<u8>>,
    pub icase: bool,
    /// The pattern is `^` followed by this literal.
    pub prefix: Option<Vec<u8>>,
    /// `^[set]*`, `^[set]+`, `[set]*$` or `[set]+$`; the flag is set for the last two.
    pub trim: Option<(ByteSet, bool)>,
}

impl Shape {
    fn new(raw: &[u8], dialect: Dialect, f: Flags) -> Self {
        let exact = !f.icase && !f.multiline;
        let literal = probe_literal(raw, dialect).map(|mut l| {
            if f.icase {
                l.make_ascii_lowercase();
            }
            l
        });
        let prefix = || probe_literal(raw.strip_prefix(b"^")?, dialect).filter(|l| !l.is_empty());
        let trim = || detect_anchored_class(raw, dialect, f);
        Self {
            literal,
            icase: f.icase,
            prefix: exact.then(prefix).flatten(),
            trim: exact.then(trim).flatten(),
        }
    }
}

pub struct Regex {
    engine: Engine,
    pub shape: Shape,
    pub multiline: bool,
    pub groups: u32,
    /// With `-z` and `M`, each NUL-delimited segment is a line of its own.
    pub nul_multiline: bool,
    pub can_be_empty: bool,
    /// A literal inside every match, for patterns that need the general engine.
    pub required: Option<memmem::Finder<'static>>,
    #[cfg(test)]
    pub anchored_end: bool,
    block: Block,
}

fn invalid<T>(r: Result<T, heme_regex::Refused>) -> Res<T> {
    r.map_err(|_| SedError::usage(INVALID))
}

/// The flags in front of a translated pattern. Without `M` a dot matches a newline; with `M` and
/// `-z` the segments are searched one by one, so `^` and `$` stay text anchors.
fn regex_flags(f: Flags) -> String {
    let nul = f.multiline && f.null_data;
    let mode = match f.multiline {
        false => "s",
        true if nul => "",
        true => "m",
    };
    let icase = if f.icase { "i" } else { "" };
    let off = if nul { "-msu" } else { "-u" };
    format!("(?{mode}{icase}{off})")
}

fn parse(body: &str, f: Flags) -> Res<Parsed> {
    invalid(parse_runtime(&(regex_flags(f) + body)))
}

/// A literal that every match holds, or its rarest byte.
fn required_literal(info: &PatternInfo, m: &Matcher, shape: &Shape, f: Flags) -> Option<Vec<u8>> {
    if f.icase {
        return None;
    }
    if let Some(prefix) = &shape.prefix {
        return Some(prefix.clone());
    }
    if let [lead] = &info.lead_literals[..]
        && !lead.is_empty()
    {
        return Some(lead.clone().into());
    }
    match m.prefilter() {
        Prefilter::Byte {
            anchor,
            has_after: false,
            ..
        }
        | Prefilter::Pair { first: anchor, .. } => (!anchor.fold).then(|| vec![anchor.b]),
        _ => None,
    }
}

impl Regex {
    pub fn new(raw: &[u8], dialect: Dialect, f: Flags) -> Res<Self> {
        let nul_multiline = f.multiline && f.null_data;
        let plain = |engine| Self {
            engine,
            shape: Shape::default(),
            multiline: f.multiline,
            groups: 0,
            nul_multiline,
            can_be_empty: true,
            required: None,
            #[cfg(test)]
            anchored_end: raw == b"$",
            block: Block::Never,
        };
        if !f.multiline && raw == b"^" {
            return Ok(plain(Engine::AnchorStart));
        }
        if !f.multiline && raw == b"$" {
            return Ok(plain(Engine::AnchorEnd));
        }
        let sep = if f.null_data { 0 } else { b'\n' };
        let shape = Shape::new(raw, dialect, f);
        // Segments between NULs hold no NUL, so such a literal is left to the general engine.
        if let Some(lit) = shape.literal.clone()
            && !(nul_multiline && lit.contains(&0))
            && !lit.is_empty()
        {
            let one_line = !lit.contains(&sep) && !nul_multiline;
            let engine = if f.icase {
                Engine::Folded(Box::new(Needle::new(&lit, true)), lit.len())
            } else {
                Engine::Literal(Box::new(memmem::Finder::new(&lit).into_owned()))
            };
            return Ok(Self {
                can_be_empty: false,
                block: if one_line { Block::Same } else { Block::Never },
                shape,
                ..plain(engine)
            });
        }
        let mut t = translate(raw, dialect, false, f)?;
        if t.has_backref {
            t = translate(raw, dialect, true, f)?;
            let options = PcreOptions {
                case_insensitive: f.icase,
                multi_line: f.multiline && !f.null_data,
                dot_all: !f.multiline,
                crlf: false,
                need_captures: true,
            };
            let m = invalid(compile_pcre_with(&format!("(?-u){}", t.ere), options))?;
            let scratch = m.scratch();
            return Ok(Self {
                groups: t.groups,
                ..plain(Engine::Pcre(Box::new((m, scratch))))
            });
        }
        let parsed = parse(&t.ere, f)?;
        let info = parsed.info();
        let options = CompileOptions {
            budget: BudgetMode::Runtime,
            longest: true,
            ..CompileOptions::default()
        };
        let matcher = invalid(Matcher::from_parsed(&parsed, options))?;
        let pike = invalid(pike_from_parsed(&parsed))?;
        let by_line = Flags {
            multiline: true,
            ..f
        };
        let block = if f.null_data || t.text_anchor {
            Block::Never
        } else if !info.can_match_newline && !t.ere.contains(['^', '$']) {
            Block::Same
        } else {
            let by_line_text = translate(raw, dialect, false, by_line)?.ere;
            let by_line_info = parse(&by_line_text, by_line)?.info();
            // Line anchors need the ordered engine, which is slower than going line by line.
            if by_line_info.can_match_newline || by_line_info.has_multiline {
                Block::Never
            } else {
                Block::Pending(raw.to_vec(), dialect, by_line)
            }
        };
        let required = required_literal(&info, &matcher, &shape, f);
        let base = Self {
            groups: t.groups,
            can_be_empty: t.nullable,
            #[cfg(test)]
            anchored_end: t.anchored_end,
            block,
            ..plain(Engine::AnchorEnd)
        };
        if !f.icase
            && t.groups <= 1
            && let Some(set) = detect_class_plus(raw, dialect, f)
        {
            return Ok(Self {
                engine: Engine::Run(set, t.groups as usize),
                ..base
            });
        }
        if !f.icase
            && !f.multiline
            && let Some(pair) = detect_pivot_pair(raw, dialect, f)
        {
            return Ok(Self {
                engine: Engine::Pair(Box::new(pair)),
                ..base
            });
        }
        if !f.icase
            && !f.multiline
            && let Some((n, lo, span)) = detect_prefixed_range(raw, dialect, f)
        {
            let prefixed = Prefixed {
                literal: memmem::Finder::new(&raw[..n]).into_owned(),
                lo,
                span,
                grouped: t.groups == 1,
            };
            return Ok(Self {
                engine: Engine::Prefixed(Box::new(prefixed)),
                ..base
            });
        }
        let pike_end = if t.groups > 0 {
            let end = parse(&format!("(?:{})\\z", t.ere), f).ok();
            end.and_then(|p| pike_from_parsed(&p).ok())
        } else {
            None
        };
        let work = pike.work();
        let wrap = || detect_fixed_single_cap(&t.ere);
        let automaton = Automaton {
            scratch: matcher.scratch(),
            matcher,
            pike,
            work,
            pike_end: pike_end.map(|p| {
                let work = p.work();
                (p, work)
            }),
            anchored: info.anchored_start && (!f.multiline || nul_multiline),
            cap1_wrap: (!f.icase && t.groups == 1).then(wrap).flatten(),
        };
        Ok(Self {
            engine: Engine::Automaton(Box::new(automaton)),
            shape,
            required: required.map(|l| memmem::Finder::new(&l).into_owned()),
            ..base
        })
    }

    pub fn has_block_form(&self) -> bool {
        !matches!(self.block, Block::Never)
    }

    /// The regex to use on whole blocks. Only call it when `has_block_form` holds.
    pub fn block_form(&mut self) -> Res<&mut Self> {
        if let Block::Pending(raw, dialect, f) = &self.block {
            self.block = Block::Ready(Box::new(Self::new(raw, *dialect, *f)?));
        }
        if let Block::Same = self.block {
            return Ok(self);
        }
        match &mut self.block {
            Block::Ready(r) => Ok(r),
            _ => unreachable!("the caller checked has_block_form"),
        }
    }

    /// The set and group of `[set]+`.
    pub fn as_run(&self) -> Option<(&ByteSet, usize)> {
        match &self.engine {
            Engine::Run(s, g) => Some((s, *g)),
            _ => None,
        }
    }

    pub fn as_pair(&self) -> Option<&Pair> {
        match &self.engine {
            Engine::Pair(p) => Some(p),
            _ => None,
        }
    }

    pub fn is_anchor_start(&self) -> bool {
        matches!(self.engine, Engine::AnchorStart)
    }

    pub fn is_anchor_end(&self) -> bool {
        matches!(self.engine, Engine::AnchorEnd)
    }

    #[cfg(test)]
    pub fn uses_pike(&self) -> bool {
        matches!(&self.engine, Engine::Automaton(a) if a.matcher.uses_pike())
    }

    /// Whether every match starts at the start of the text, and ends at its end.
    #[cfg(test)]
    pub fn anchors(&self) -> [bool; 2] {
        let start = match &self.engine {
            Engine::Automaton(a) => a.anchored,
            _ => self.is_anchor_start(),
        };
        [start, self.anchored_end]
    }

    pub fn is_match(&mut self, hay: &[u8]) -> Res<bool> {
        if !self.nul_multiline {
            return self.is_match_segment(hay);
        }
        for seg in hay.split(|b| *b == 0) {
            if self.is_match_segment(seg)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn is_match_segment(&mut self, hay: &[u8]) -> Res<bool> {
        match &mut self.engine {
            Engine::AnchorStart | Engine::AnchorEnd => Ok(true),
            Engine::Automaton(a) => Ok(a.matcher.is_match_bytes_at_scratch(hay, 0, &mut a.scratch)),
            _ => Ok(self.find_at(hay, 0)?.is_some()),
        }
    }

    /// The first match at or after `from`.
    pub fn find_at(&mut self, hay: &[u8], from: usize) -> Res<Option<Span>> {
        if from > hay.len() {
            return Ok(None);
        }
        let at = |p| Some(Span { lo: p, hi: p });
        Ok(match &mut self.engine {
            Engine::Run(set, _) => run(set, hay, from),
            Engine::Pair(p) => p.find(hay, from).map(|(sp, _)| sp),
            Engine::Prefixed(p) => p.find(hay, from),
            Engine::Literal(f) => f.find(&hay[from..]).map(|p| Span {
                lo: from + p,
                hi: from + p + f.needle().len(),
            }),
            Engine::Folded(n, len) => n
                .find(hay, from, (hay.len() + 1).saturating_sub(*len))
                .map(|lo| Span { lo, hi: lo + *len }),
            Engine::AnchorStart if from == 0 => at(0),
            Engine::AnchorStart => None,
            Engine::AnchorEnd => at(hay.len()),
            Engine::Automaton(a) => a.find(hay, from),
            Engine::Pcre(x) => {
                let (m, sc) = &mut **x;
                m.try_find_at_scratch(hay, from, sc).map_err(limit)?
            }
        })
    }

    /// The first match with its groups.
    pub fn captures_at(&mut self, hay: &[u8], from: usize) -> Res<Option<Caps>> {
        if let Engine::Pair(p) = &self.engine {
            return Ok(p.find(hay, from).map(|(sp, at)| {
                let mut c = Caps::default();
                c[p.groups[0]] = Some(Span { lo: sp.lo, hi: at });
                c[p.groups[1]] = Some(Span {
                    lo: at + 1,
                    hi: sp.hi,
                });
                c[0] = Some(sp);
                c
            }));
        }
        let Some(sp) = self.find_at(hay, from)? else {
            return Ok(None);
        };
        let mut c = Caps::default();
        match &mut self.engine {
            Engine::Automaton(a) => c = a.captures(hay, sp),
            Engine::Pcre(x) => {
                let (m, sc) = &mut **x;
                let groups = m.try_captures_at_scratch(hay, sp.lo, sc).map_err(limit)?;
                for (to, g) in c.iter_mut().zip(groups.unwrap_or_default()) {
                    *to = g;
                }
            }
            Engine::Run(_, group) => c[*group] = Some(sp),
            Engine::Prefixed(p) if p.grouped => {
                let lo = sp.lo + p.literal.needle().len();
                c[1] = Some(Span { lo, hi: sp.hi });
            }
            _ => {}
        }
        c[0] = Some(sp);
        Ok(Some(c))
    }
}

fn run(set: &ByteSet, hay: &[u8], from: usize) -> Option<Span> {
    let lo = from + hay.get(from..)?.iter().position(|b| set.has(*b))?;
    let len = hay[lo..].iter().position(|b| !set.has(*b));
    Some(Span {
        lo,
        hi: len.map_or(hay.len(), |n| lo + n),
    })
}

impl Pair {
    /// The next match and the position of its separator.
    fn find(&self, hay: &[u8], from: usize) -> Option<(Span, usize)> {
        for p in memchr::memchr_iter(self.byte, hay.get(from..)?) {
            let at = from + p;
            let left = hay[from..at].iter().rev();
            let left = left.take_while(|b| self.left.has(**b)).count();
            let right = hay[at + 1..].iter();
            let right = right.take_while(|b| self.right.has(**b)).count();
            if left > 0 && right > 0 {
                let (lo, hi) = (at - left, at + 1 + right);
                return Some((Span { lo, hi }, at));
            }
        }
        None
    }
}

impl Prefixed {
    fn find(&self, hay: &[u8], from: usize) -> Option<Span> {
        for p in self.literal.find_iter(&hay[from..]) {
            let lo = from + p;
            let start = lo + self.literal.needle().len();
            let digits = hay[start..].iter();
            let is_in = |b: &&u8| b.wrapping_sub(self.lo) <= self.span;
            let n = digits.take_while(is_in).count();
            if n > 0 {
                return Some(Span { lo, hi: start + n });
            }
        }
        None
    }
}

fn limit(_: MatchLimitExceeded) -> SedError {
    SedError::usage("regex match step limit exceeded")
}

impl Automaton {
    fn find(&mut self, hay: &[u8], from: usize) -> Option<Span> {
        if self.anchored && from > 0 {
            None
        } else if self.matcher.uses_pike() {
            self.matcher
                .find_bytes_at_scratch(hay, from, &mut self.scratch)
        } else {
            self.matcher.find_bytes_at(hay, from)
        }
    }

    /// The groups of the match `sp` that `find` returned.
    fn captures(&mut self, hay: &[u8], sp: Span) -> Caps {
        if let Some((pre, suf)) = self.cap1_wrap.filter(|(a, b)| sp.hi - sp.lo >= a + b) {
            let mut c = Caps::default();
            c[1] = Some(Span {
                lo: sp.lo + pre,
                hi: sp.hi - suf,
            });
            return c;
        }
        let first = captures_bytes(&self.pike, &mut self.work, hay, sp.lo);
        if let Some(c) = first.as_ref().filter(|c| c.get(0) == Some(sp)) {
            return copy_caps(c);
        }
        if let Some((pike, work)) = &mut self.pike_end
            && let Some(c) = captures_bytes(pike, work, &hay[..sp.hi], sp.lo)
            && c.get(0) == Some(sp)
        {
            return copy_caps(&c);
        }
        first.map_or(Caps::default(), |c| copy_caps(&c))
    }
}

fn copy_caps(c: &Captures) -> Caps {
    std::array::from_fn(|i| c.get(i))
}
