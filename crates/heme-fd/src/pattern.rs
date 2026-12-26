//! How PATTERN is compared: not at all, as a literal (`-F`, or a pattern without a regex
//! metacharacter), as a whole name (`--exact`), as a glob (`-g`), or as a regex. Each compiles once
//! to the cheapest matcher that answers it.

use crate::fold::Wide;
use crate::glob::glob_class_end;
use crate::pair::{Pair, alpha_mask, eq_folded_lower};
use heme_regex::{CompileOptions, Matcher, PatternInfo, Refused};
use heme_walk::{CaseMode, glob_at_bytes};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Literal,
    /// `--exact`: the whole subject, literally.
    Exact,
    Glob,
    Regex,
}

/// The byte range a pattern matched; empty when there is nothing to highlight.
pub type Span = (usize, usize);

/// A literal at one end of a name. The byte farthest from the name's inside is compared first.
#[derive(Clone, Debug)]
pub(crate) struct Edge {
    pub(crate) lit: Box<[u8]>,
    /// The outermost byte and its folding mask.
    byte: u8,
    mask: u8,
    folded: bool,
}

impl Edge {
    fn new(lit: &[u8], folded: bool, suffix: bool) -> Edge {
        let lit: Box<[u8]> = if folded {
            lit.to_ascii_lowercase().into()
        } else {
            lit.into()
        };
        let byte = lit[if suffix { lit.len() - 1 } else { 0 }];
        Edge {
            byte,
            mask: if folded { alpha_mask(byte) } else { 0 },
            folded,
            lit,
        }
    }

    pub(crate) fn prefix(lit: &[u8], folded: bool) -> Edge {
        Edge::new(lit, folded, false)
    }

    pub(crate) fn suffix(lit: &[u8], folded: bool) -> Edge {
        Edge::new(lit, folded, true)
    }

    #[inline(always)]
    fn same(&self, buf: &[u8], lit: &[u8]) -> bool {
        if self.folded {
            eq_folded_lower(buf, lit)
        } else {
            buf == lit
        }
    }

    #[inline(always)]
    pub(crate) fn starts(&self, buf: &[u8]) -> bool {
        let len = self.lit.len();
        buf.len() >= len
            && buf[0] | self.mask == self.byte
            && self.same(&buf[1..len], &self.lit[1..])
    }

    #[inline(always)]
    pub(crate) fn ends(&self, buf: &[u8]) -> bool {
        let len = self.lit.len();
        buf.len() >= len
            && buf[buf.len() - 1] | self.mask == self.byte
            && self.same(&buf[buf.len() - len..buf.len() - 1], &self.lit[..len - 1])
    }
}

pub(crate) enum Compiled {
    Empty,
    /// A substring, exact or with ASCII case folded.
    Literal(Pair),
    Whole(Box<[u8]>),
    /// `--exact` with ASCII case folded; the needle is lowercase.
    WholeFolded(Box<[u8]>),
    /// Unicode simple case folding, for needles outside ASCII.
    Wide(Wide),
    /// `--exact` with the same folding: the first match must span the subject.
    WholeWide(Wide),
    /// The glob `*`.
    GlobAny,
    /// `*suffix`, `prefix*`, `prefix*suffix` and `*middle*`, for names without a separator.
    GlobSuffix(Edge),
    GlobPrefix(Edge),
    GlobAffix(Edge, Edge),
    GlobContains(Pair),
    Glob {
        pat: Box<[u8]>,
        folded: bool,
    },
    Regex {
        re: Box<Matcher>,
        /// A literal every match contains, looked for first.
        pre: Option<Pair>,
    },
}

/// A compiled pattern and those of `--and`, which must all match the same subject.
pub struct Pattern {
    pub(crate) compiled: Compiled,
    /// Whether the subject is the whole path (`-p`) and not the name.
    pub(crate) on_path: bool,
    pub(crate) ands: Vec<Compiled>,
}

fn has_letter(b: &[u8]) -> bool {
    b.iter().any(u8::is_ascii_alphabetic)
}

fn case_mode(folded: bool) -> CaseMode {
    if folded {
        CaseMode::Insensitive
    } else {
        CaseMode::Sensitive
    }
}

/// The one ASCII literal that every match of the pattern contains.
fn required_literal(info: &PatternInfo) -> Option<Pair> {
    let [required] = &info.required_literals[..] else {
        return None;
    };
    let text = required.text.as_bytes();
    if text.len() < 2 || !text.is_ascii() {
        return None;
    }
    Some(if required.fold && has_letter(text) {
        Pair::folded(text)
    } else {
        Pair::exact(text)
    })
}

/// Compiles a regex with Unicode classes, as `fd` does, and refuses lookaround, as `fd` does.
fn compile_regex(text: &str, fold: bool) -> Result<Compiled, Refused> {
    let prefix = if fold { "(?i)" } else { "" };
    // The refused range must be that of the pattern the user wrote.
    let unshift = |mut r: Refused| {
        r.from = r.from.saturating_sub(prefix.len());
        r.to = r.to.saturating_sub(prefix.len());
        r
    };
    let parsed = heme_regex::parse_unicode(&format!("{prefix}{text}")).map_err(unshift)?;
    let info = parsed.info();
    if info.has_lookaround {
        return Err(Refused {
            from: 0,
            to: text.len(),
            why: "lookaround is not supported, as fd refuses it too (use -g or -F for a literal)"
                .into(),
        });
    }
    let re = Matcher::from_parsed(&parsed, CompileOptions::default()).map_err(unshift)?;
    Ok(Compiled::Regex {
        re: Box::new(re),
        pre: required_literal(&info),
    })
}

/// Compiles a glob of literals and `*` to a comparison of its edges or middle. `*` never crosses a
/// separator, so this only holds for names.
fn compile_glob(pat: &[u8], folded: bool, on_path: bool) -> Compiled {
    let general = || Compiled::Glob {
        pat: pat.into(),
        folded,
    };
    if pat.iter().any(|b| b"?[]{}\\/".contains(b)) {
        return general();
    }
    if !pat.contains(&b'*') {
        return if folded && has_letter(pat) {
            Compiled::WholeFolded(pat.to_ascii_lowercase().into())
        } else {
            Compiled::Whole(pat.into())
        };
    }
    if on_path {
        return general();
    }
    let lits: Vec<&[u8]> = pat
        .split(|&b| b == b'*')
        .filter(|s| !s.is_empty())
        .collect();
    let (lead, trail) = (pat.starts_with(b"*"), pat.ends_with(b"*"));
    match lits[..] {
        [] => Compiled::GlobAny,
        [lit] => {
            let folded = folded && has_letter(lit);
            match (lead, trail) {
                (true, false) => Compiled::GlobSuffix(Edge::suffix(lit, folded)),
                (false, true) => Compiled::GlobPrefix(Edge::prefix(lit, folded)),
                _ if folded => Compiled::GlobContains(Pair::folded(lit)),
                _ => Compiled::GlobContains(Pair::exact(lit)),
            }
        }
        [prefix, suffix] if !lead && !trail => {
            let folded = folded && (has_letter(prefix) || has_letter(suffix));
            Compiled::GlobAffix(Edge::prefix(prefix, folded), Edge::suffix(suffix, folded))
        }
        _ => general(),
    }
}

fn compile(text: &[u8], kind: Kind, fold: bool, on_path: bool) -> Result<Compiled, Refused> {
    if text.is_empty() {
        return Ok(Compiled::Empty);
    }
    let wide_fold = fold && !text.is_ascii();
    let fold_letters = fold && has_letter(text);
    Ok(match kind {
        Kind::Literal if wide_fold => Compiled::Wide(Wide::new(text)),
        Kind::Literal if fold_letters => Compiled::Literal(Pair::folded(text)),
        Kind::Literal => Compiled::Literal(Pair::exact(text)),
        Kind::Exact if wide_fold => Compiled::WholeWide(Wide::new(text)),
        Kind::Exact if fold_letters => Compiled::WholeFolded(text.to_ascii_lowercase().into()),
        Kind::Exact => Compiled::Whole(text.into()),
        Kind::Glob => compile_glob(text, fold, on_path),
        Kind::Regex => {
            let text = std::str::from_utf8(text).expect("the parser refuses raw regex bytes");
            compile_regex(text, fold)?
        }
    })
}

impl Compiled {
    #[inline(always)]
    pub(crate) fn is_match(&self, buf: &[u8]) -> bool {
        match self {
            Compiled::Empty | Compiled::GlobAny => true,
            Compiled::Literal(pair) | Compiled::GlobContains(pair) => pair.find(buf).is_some(),
            Compiled::GlobSuffix(suffix) => suffix.ends(buf),
            Compiled::GlobPrefix(prefix) => prefix.starts(buf),
            Compiled::GlobAffix(prefix, suffix) => {
                buf.len() >= prefix.lit.len() + suffix.lit.len()
                    && suffix.ends(buf)
                    && prefix.starts(buf)
            }
            Compiled::Regex { re, pre } => {
                pre.as_ref().is_none_or(|pre| pre.find(buf).is_some())
                    && heme_regex::is_match_bytes(re, buf)
            }
            _ => self.is_match_slow(buf),
        }
    }

    fn is_match_slow(&self, buf: &[u8]) -> bool {
        match self {
            Compiled::Whole(needle) => buf == &needle[..],
            Compiled::WholeFolded(needle) => {
                buf.len() == needle.len() && eq_folded_lower(buf, needle)
            }
            Compiled::Glob { pat, folded } => glob_at_bytes(pat, buf, case_mode(*folded)),
            _ => self.span(buf).is_some(),
        }
    }

    /// The span to highlight: the match of a literal or regex, or all of `buf`.
    pub(crate) fn span(&self, buf: &[u8]) -> Option<Span> {
        match self {
            Compiled::Empty => Some((0, 0)),
            Compiled::Literal(pair) => pair.find(buf).map(|at| (at, at + pair.needle.len())),
            Compiled::Wide(needle) => needle.find(buf),
            Compiled::WholeWide(needle) => needle.find(buf).filter(|span| *span == (0, buf.len())),
            Compiled::Regex { re, pre } => {
                if pre.as_ref().is_some_and(|pre| pre.find(buf).is_none()) {
                    return None;
                }
                heme_regex::find_bytes(re, buf).map(|m| (m.lo, m.hi))
            }
            _ => self.is_match(buf).then_some((0, buf.len())),
        }
    }
}

/// What a `-p` pattern says about all the entries of one directory. The absolute path of the
/// directory ends with a separator and no name holds one, so a match across the two must have the
/// last separator of the pattern there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PathDirMode {
    /// The directory itself matches, and so does every entry.
    All,
    /// No entry can match.
    None,
    /// The pattern has no separator: only the name can match.
    Leaf,
    /// The rest of the pattern, from this offset, must start the name.
    LeafPrefix(usize),
    /// The literal that the regex requires has no separator: the name must contain it, and then
    /// the whole path is compared.
    RegexLeaf,
    /// The rest of that literal, from this offset, must start the name first.
    RegexLeafPrefix(usize),
    /// The rest of the glob, from this offset, must match the name.
    GlobLeaf(usize),
    /// The rest of the glob is `*` and this literal, which must end the name.
    GlobSuffix(usize),
    /// As `GlobSuffix`, but the whole path must match as well.
    GlobSuffixThenPath(usize),
    /// The whole path must be compared.
    Path,
}

impl Pattern {
    pub fn new(text: &[u8], kind: Kind, fold: bool, on_path: bool) -> Result<Self, Refused> {
        Ok(Pattern {
            compiled: compile(text, kind, fold, on_path)?,
            on_path,
            ands: Vec::new(),
        })
    }

    /// Requires one more pattern on the same subject.
    pub fn and(&mut self, text: &[u8], kind: Kind, fold: bool) -> Result<(), Refused> {
        self.ands.push(compile(text, kind, fold, self.on_path)?);
        Ok(())
    }

    /// Whether every entry matches without looking at it.
    #[inline]
    pub fn is_empty(&self) -> bool {
        matches!(self.compiled, Compiled::Empty) && self.ands.is_empty()
    }

    #[inline]
    fn extra_match(&self, buf: &[u8]) -> bool {
        self.ands.iter().all(|extra| extra.is_match(buf))
    }

    /// Whether every pattern matches `buf`.
    #[inline(always)]
    pub fn is_match(&self, buf: &[u8]) -> bool {
        self.compiled.is_match(buf) && self.extra_match(buf)
    }

    /// The span to highlight in `buf`, when every pattern matches it.
    pub fn span(&self, buf: &[u8]) -> Option<Span> {
        if !self.extra_match(buf) {
            return None;
        }
        self.compiled.span(buf)
    }

    /// The offsets to highlight in `body`, which ends with the name `leaf`, or `None` when the
    /// entry is not selected.
    pub(crate) fn span_in(&self, body: &[u8], leaf: &[u8]) -> Option<Span> {
        if self.is_empty() {
            return Some((0, 0));
        }
        if self.on_path {
            return self.span(body);
        }
        let off = body.len().saturating_sub(leaf.len());
        self.span(leaf).map(|(lo, hi)| (off + lo, off + hi))
    }

    /// Decides for the directory `abs_dir`, which ends with a separator, what its entries must
    /// satisfy.
    pub(crate) fn path_dir_mode(&self, abs_dir: &[u8]) -> PathDirMode {
        if !self.ands.is_empty() || !abs_dir.ends_with(b"/") {
            return PathDirMode::Path;
        }
        match &self.compiled {
            Compiled::Empty => PathDirMode::All,
            Compiled::Literal(pair) => literal_dir_mode(pair, abs_dir),
            Compiled::Regex { pre: Some(pre), .. } if abs_dir.len() >= 2 => {
                match literal_dir_mode(pre, abs_dir) {
                    PathDirMode::Leaf => PathDirMode::RegexLeaf,
                    PathDirMode::LeafPrefix(off) => PathDirMode::RegexLeafPrefix(off),
                    PathDirMode::None => PathDirMode::None,
                    _ => PathDirMode::Path,
                }
            }
            Compiled::Glob { pat, folded } if abs_dir.len() >= 2 => {
                glob_dir_mode(pat, *folded, abs_dir)
            }
            _ => PathDirMode::Path,
        }
    }

    /// Whether the entry `leaf` of `abs_dir` satisfies `mode`. `abs_dir` is restored afterwards.
    pub(crate) fn matches_in_dir(
        &self,
        mode: PathDirMode,
        abs_dir: &mut Vec<u8>,
        leaf: &[u8],
    ) -> bool {
        let mut whole = |pattern: &Pattern| {
            let len = abs_dir.len();
            abs_dir.extend_from_slice(leaf);
            let hit = pattern.is_match(abs_dir);
            abs_dir.truncate(len);
            hit
        };
        match (mode, &self.compiled) {
            (PathDirMode::All, _) => true,
            (PathDirMode::None, _) => false,
            (PathDirMode::Leaf, _) => self.is_match(leaf),
            (PathDirMode::LeafPrefix(off), Compiled::Literal(pair)) => pair.rest_starts(off, leaf),
            (PathDirMode::RegexLeaf, Compiled::Regex { pre: Some(pre), .. }) => {
                pre.find(leaf).is_some() && whole(self)
            }
            (PathDirMode::RegexLeafPrefix(off), Compiled::Regex { pre: Some(pre), .. }) => {
                pre.rest_starts(off, leaf) && whole(self)
            }
            (PathDirMode::GlobLeaf(off), Compiled::Glob { pat, folded }) => {
                glob_at_bytes(&pat[off..], leaf, case_mode(*folded))
            }
            (
                PathDirMode::GlobSuffix(off) | PathDirMode::GlobSuffixThenPath(off),
                Compiled::Glob { pat, folded },
            ) => {
                let tail = &pat[off..];
                let ends = leaf.len() >= tail.len() && {
                    let end = &leaf[leaf.len() - tail.len()..];
                    if *folded {
                        end.eq_ignore_ascii_case(tail)
                    } else {
                        end == tail
                    }
                };
                ends && (matches!(mode, PathDirMode::GlobSuffix(_)) || whole(self))
            }
            _ => whole(self),
        }
    }
}

/// [`Pattern::path_dir_mode`] of a literal.
fn literal_dir_mode(pair: &Pair, abs_dir: &[u8]) -> PathDirMode {
    if pair.find(abs_dir).is_some() {
        return PathDirMode::All;
    }
    let Some(slash) = memchr::memrchr(b'/', &pair.needle) else {
        return PathDirMode::Leaf;
    };
    let head = &pair.needle[..=slash];
    let crosses = abs_dir.len() >= head.len() && {
        let tail = &abs_dir[abs_dir.len() - head.len()..];
        if pair.exact {
            tail == head
        } else {
            eq_folded_lower(tail, head)
        }
    };
    if crosses {
        PathDirMode::LeafPrefix(head.len())
    } else {
        PathDirMode::None
    }
}

/// [`Pattern::path_dir_mode`] of a glob. The part before its last separator is matched against the
/// directory once, when neither part can take in more than its own segments.
fn glob_dir_mode(pat: &[u8], folded: bool, abs_dir: &[u8]) -> PathDirMode {
    let mut last_slash = None;
    let mut tail_globstar = false;
    let mut i = 0;
    while i < pat.len() {
        match pat[i] {
            b'\\' => {
                if pat.get(i + 1) == Some(&b'/') {
                    return PathDirMode::Path;
                }
                i += 2;
                continue;
            }
            b'[' => {
                let Ok(end) = glob_class_end(pat, i) else {
                    return PathDirMode::Path;
                };
                if pat[i..end].iter().any(|b| matches!(b, b'/' | b':')) {
                    return PathDirMode::Path;
                }
                i = end;
                continue;
            }
            b'{' => return PathDirMode::Path,
            b'/' => {
                last_slash = Some(i);
                tail_globstar = false;
            }
            b'*' if last_slash.is_some() && pat.get(i + 1) == Some(&b'*') => tail_globstar = true,
            _ => {}
        }
        i += 1;
    }
    let Some(slash) = last_slash.filter(|&slash| slash > 0 && slash + 1 < pat.len()) else {
        return PathDirMode::Path;
    };
    if tail_globstar {
        return PathDirMode::Path;
    }
    let leaf = &pat[slash + 1..];
    let plain_suffix =
        leaf.len() > 1 && leaf[0] == b'*' && !leaf[1..].iter().any(|b| b"*?[]{}\\".contains(b));
    if pat[..slash].ends_with(b"**") {
        return if plain_suffix {
            PathDirMode::GlobSuffixThenPath(slash + 2)
        } else {
            PathDirMode::Path
        };
    }
    let dir = &abs_dir[..abs_dir.len() - 1];
    if !glob_at_bytes(&pat[..slash], dir, case_mode(folded)) {
        PathDirMode::None
    } else if plain_suffix {
        PathDirMode::GlobSuffix(slash + 2)
    } else {
        PathDirMode::GlobLeaf(slash + 1)
    }
}
