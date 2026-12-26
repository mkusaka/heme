//! Finds matches the way Blood does: by priority, or the longest one where Blood's DFA answers.
use crate::pattern::{Part, Pattern};
use crate::pike::Pike;
use regex_automata::hybrid::dfa::{Cache, DFA};
use regex_automata::meta::Regex as Meta;
use regex_automata::nfa::thompson::{self, NFA, pikevm::PikeVM};
use regex_automata::util::captures::Captures;
use regex_automata::{Anchored, Input, MatchKind};
use regex_syntax::hir::{ClassUnicode, Hir};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub lo: usize,
    pub hi: usize,
}

/// Group spans of a match; the first one is the whole match.
pub type Groups = Vec<Option<Span>>;

struct Longest {
    dfa: DFA,
    cache: Cache,
    nfa: NFA,
}

enum Engine {
    Literal(Box<memchr::memmem::Finder<'static>>),
    /// One or more bytes of an ASCII class.
    Run(Table),
    Pair(Pair),
    Automaton {
        meta: Meta,
        caps: Captures,
        longest: Option<Box<Longest>>,
    },
    Pike(Pike),
}

type Table = Box<[bool; 256]>;

/// `([class]+)c([class]+)` where neither class holds `c`: a byte search finds the separator, and
/// both sides are plain runs.
struct Pair {
    left: Table,
    byte: u8,
    right: Table,
    /// The group number of each side, 0 for none.
    groups: [usize; 2],
}

impl Pair {
    /// The next match and the position of its separator.
    fn find(&self, hay: &[u8], from: usize) -> Option<(Span, usize)> {
        for p in memchr::memchr_iter(self.byte, &hay[from..]) {
            let at = from + p;
            let left = hay[from..at].iter().rev();
            let left = left.take_while(|b| self.left[usize::from(**b)]).count();
            let right = hay[at + 1..].iter();
            let right = right.take_while(|b| self.right[usize::from(**b)]).count();
            if left > 0 && right > 0 {
                let (lo, hi) = (at - left, at + 1 + right);
                return Some((Span { lo, hi }, at));
            }
        }
        None
    }
}

fn pair(p: &Part) -> Option<Pair> {
    let Part::Series(v) = p else { return None };
    let [l, Part::Symbol(mid), r] = &v[..] else {
        return None;
    };
    let side = |p| match p {
        &Part::Capture { index, ref body } => Some((run_table(body)?, index)),
        p => Some((run_table(p)?, 0)),
    };
    let ((left, g1), (right, g2)) = (side(l)?, side(r)?);
    let [only] = mid.ranges() else { return None };
    let c = only.start();
    if c != only.end() || !c.is_ascii() {
        return None;
    }
    let byte = c as u8;
    (!left[usize::from(byte)] && !right[usize::from(byte)]).then_some(Pair {
        left,
        byte,
        right,
        groups: [g1, g2],
    })
}

pub struct Matcher {
    engine: Engine,
}

fn build<T, E: std::fmt::Display>(r: Result<T, E>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

impl Matcher {
    pub fn literal(needle: &[u8]) -> Self {
        let finder = Box::new(memchr::memmem::Finder::new(needle).into_owned());
        Self {
            engine: Engine::Literal(finder),
        }
    }

    pub fn new(p: &Pattern, with_groups: bool) -> Result<Self, String> {
        let first_priority =
            with_groups || p.has_choice || p.has_lazy || p.has_multiline || p.mixed_anchor;
        let engine = if p.has_lookahead {
            Engine::Pike(Pike::new(&p.root, p.names.len(), !first_priority))
        } else if let Some(t) = run_table(&p.root) {
            Engine::Run(t)
        } else if let Some(x) = pair(&p.root) {
            Engine::Pair(x)
        } else {
            let hir = p.root.to_hir();
            let cfg = Meta::config()
                .utf8_empty(false)
                .nfa_size_limit(None)
                .hybrid_cache_capacity(8 << 20);
            let meta = build(Meta::builder().configure(cfg).build_from_hir(&hir))?;
            let longest = if first_priority || greedy_is_longest(&p.root) {
                None
            } else {
                Some(Box::new(build_longest(&hir)?))
            };
            Engine::Automaton {
                caps: meta.create_captures(),
                meta,
                longest,
            }
        };
        Ok(Self { engine })
    }

    pub fn find_at(&mut self, hay: &[u8], at: usize) -> Option<Span> {
        match &mut self.engine {
            Engine::Literal(f) => f.find(&hay[at..]).map(|p| Span {
                lo: at + p,
                hi: at + p + f.needle().len(),
            }),
            Engine::Run(t) => {
                let is_in = |b: &u8| t[usize::from(*b)];
                let lo = at + hay[at..].iter().position(is_in)?;
                let len = hay[lo..].iter().position(|b| !is_in(b));
                Some(Span {
                    lo,
                    hi: len.map_or(hay.len(), |n| lo + n),
                })
            }
            Engine::Pair(p) => p.find(hay, at).map(|(sp, _)| sp),
            Engine::Automaton { meta, longest, .. } => {
                let m = meta.search(&Input::new(hay).range(at..))?;
                let (lo, hi) = (m.start(), m.end());
                let hi = longest.as_mut().map_or(hi, |l| l.end(hay, lo).max(hi));
                Some(Span { lo, hi })
            }
            Engine::Pike(p) => p.search(hay, at)?[0],
        }
    }

    /// Writes the groups of the next match into `out`.
    pub fn groups_at(&mut self, hay: &[u8], at: usize, out: &mut Groups) -> Option<Span> {
        out.clear();
        match &mut self.engine {
            Engine::Automaton { meta, caps, .. } => {
                meta.search_captures(&Input::new(hay).range(at..), caps);
                out.extend(caps.iter().map(|s| {
                    s.map(|s| Span {
                        lo: s.start,
                        hi: s.end,
                    })
                }));
            }
            Engine::Pike(p) => out.extend(p.search(hay, at)?),
            Engine::Pair(p) => {
                let (sp, at) = p.find(hay, at)?;
                let hi = at;
                out.resize(3, None);
                out[p.groups[0]] = Some(Span { lo: sp.lo, hi });
                out[p.groups[1]] = Some(Span {
                    lo: at + 1,
                    hi: sp.hi,
                });
                out[0] = Some(sp);
            }
            _ => out.push(self.find_at(hay, at)),
        }
        *out.first()?
    }
}

fn build_longest(hir: &Hir) -> Result<Longest, String> {
    let cfg = thompson::Config::new()
        .utf8(false)
        .nfa_size_limit(None)
        .which_captures(thompson::WhichCaptures::Implicit);
    let nfa = build(thompson::Compiler::new().configure(cfg).build_from_hir(hir))?;
    let cfg = DFA::config()
        .match_kind(MatchKind::All)
        .unicode_word_boundary(true)
        .cache_capacity(8 << 20)
        .skip_cache_capacity_check(true);
    let dfa = build(DFA::builder().configure(cfg).build_from_nfa(nfa.clone()))?;
    let cache = dfa.create_cache();
    Ok(Longest { dfa, cache, nfa })
}

impl Longest {
    fn end(&mut self, hay: &[u8], lo: usize) -> usize {
        let input = Input::new(hay).range(lo..).anchored(Anchored::Yes);
        if let Ok(m) = self.dfa.try_search_fwd(&mut self.cache, &input) {
            return m.map_or(lo, |m| m.offset());
        }
        // The DFA gives up on a Unicode word boundary next to non-ASCII text.
        let cfg = PikeVM::config().match_kind(MatchKind::All);
        let vm = PikeVM::builder()
            .configure(cfg)
            .build_from_nfa(self.nfa.clone())
            .expect("the NFA was already accepted");
        let mut caps = vm.create_captures();
        vm.search(&mut vm.create_cache(), &input, &mut caps);
        caps.get_match().map_or(lo, |m| m.end())
    }
}

fn run_table(p: &Part) -> Option<Table> {
    let Part::Repeat {
        body,
        min: 1,
        max: None,
        lazy: false,
        possessive: false,
    } = p
    else {
        return None;
    };
    let Part::Symbol(set) = &**body else {
        return None;
    };
    if set.iter().any(|r| !r.end().is_ascii()) {
        return None;
    }
    let mut t = Box::new([false; 256]);
    for r in set.iter() {
        t[r.start() as usize..=r.end() as usize].fill(true);
    }
    Some(t)
}

/// `(first characters, may be empty, fixed length)`.
pub fn shape(p: &Part) -> (ClassUnicode, bool, Option<u64>) {
    match p {
        Part::Nothing | Part::Look(_) | Part::Not { .. } => (ClassUnicode::empty(), true, Some(0)),
        Part::Symbol(s) => (s.clone(), false, Some(1)),
        Part::Capture { body, .. } => shape(body),
        Part::Series(v) => {
            let (mut first, mut empty, mut len) = (ClassUnicode::empty(), true, Some(0u64));
            for x in v {
                let (f, e, l) = shape(x);
                if empty {
                    first.union(&f);
                }
                empty &= e;
                len = len.zip(l).map(|(a, b)| a + b);
            }
            (first, empty, len)
        }
        // Alternations always use priority order, so precision does not matter here.
        Part::Choice(v) => {
            let mut first = ClassUnicode::empty();
            v.iter().for_each(|x| first.union(&shape(x).0));
            (first, true, None)
        }
        Part::Repeat { body, min, max, .. } => {
            let (f, e, l) = shape(body);
            let len = l.filter(|_| *max == Some(*min));
            (f, e || *min == 0, len.map(|l| l * u64::from(*min)))
        }
    }
}

fn ungroup(mut p: &Part) -> &Part {
    while let Part::Capture { body, .. } = p {
        p = body;
    }
    p
}

/// Whether the first match by priority is provably the longest too: every item of variable
/// length repeats one symbol that cannot be confused with whatever follows it.
fn greedy_is_longest(p: &Part) -> bool {
    let p = ungroup(p);
    if shape(p).2.is_some() {
        return true;
    }
    let items = match p {
        Part::Series(v) => &v[..],
        _ => std::slice::from_ref(p),
    };
    let (mut first, mut fixed) = (ClassUnicode::empty(), true);
    for item in items.iter().rev() {
        let x = ungroup(item);
        let (f, empty, len) = shape(x);
        if len.is_none() {
            let Part::Repeat { body, .. } = x else {
                return false;
            };
            let Part::Symbol(s) = ungroup(body) else {
                return false;
            };
            let mut common = s.clone();
            common.intersect(&first);
            if !fixed && !common.ranges().is_empty() {
                return false;
            }
            fixed = false;
        }
        if empty {
            first.union(&f);
        } else {
            first = f;
        }
    }
    true
}
