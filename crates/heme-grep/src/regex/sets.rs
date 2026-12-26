//! Scalar sets: sorted, disjoint, half-open ranges, plus the Unicode 16 tables behind them.
//!
//! Codes below `SCALARS` are Unicode scalars. `RAW_BASE..RAW_END` stands for the raw bytes
//! `0x80..=0xFF` that byte mode (`(?-u)`) matches one at a time.
use regex_syntax::hir::{ClassUnicode, ClassUnicodeRange, HirKind};

pub const SCALARS: u32 = 0x11_0000;
pub const RAW_BASE: u32 = SCALARS;
pub const RAW_END: u32 = SCALARS + 128;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Set(pub Vec<(u32, u32)>);

impl Set {
    pub fn one(c: u32) -> Set {
        Set(vec![(c, c + 1)])
    }

    pub fn range(lo: u32, hi: u32) -> Set {
        Set(vec![(lo, hi)])
    }

    pub fn from_ranges(ranges: &[(u32, u32)]) -> Set {
        let mut v = ranges.to_vec();
        v.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::with_capacity(v.len());
        for (lo, hi) in v {
            match out.last_mut() {
                Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
                _ => out.push((lo, hi)),
            }
        }
        Set(out)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn contains(&self, c: u32) -> bool {
        let i = self.0.partition_point(|r| r.1 <= c);
        self.0.get(i).is_some_and(|r| r.0 <= c)
    }

    pub fn union(&self, other: &Set) -> Set {
        let mut v = self.0.clone();
        v.extend_from_slice(&other.0);
        Set::from_ranges(&v)
    }

    pub fn complement_to(&self, limit: u32) -> Set {
        let (mut out, mut at) = (vec![], 0);
        for &(lo, hi) in &self.0 {
            if lo >= limit {
                break;
            }
            if lo > at {
                out.push((at, lo));
            }
            at = at.max(hi.min(limit));
        }
        if at < limit {
            out.push((at, limit));
        }
        Set(out)
    }

    pub fn complement(&self) -> Set {
        self.complement_to(SCALARS)
    }

    pub fn byte_complement(&self) -> Set {
        self.complement_to(128)
            .union(&Set::range(RAW_BASE, RAW_END).difference(self))
    }

    pub fn intersect(&self, other: &Set) -> Set {
        let (mut out, mut i, mut j) = (vec![], 0, 0);
        while i < self.0.len() && j < other.0.len() {
            let (a, b) = (self.0[i], other.0[j]);
            let (lo, hi) = (a.0.max(b.0), a.1.min(b.1));
            if lo < hi {
                out.push((lo, hi));
            }
            if a.1 < b.1 {
                i += 1;
            } else {
                j += 1;
            }
        }
        Set(out)
    }

    pub fn difference(&self, other: &Set) -> Set {
        self.intersect(&other.complement_to(RAW_END))
    }

    pub fn has_raw_bytes(&self) -> bool {
        self.0.last().is_some_and(|r| r.1 > RAW_BASE)
    }

    /// The only member, when there is exactly one.
    pub fn single(&self) -> Option<u32> {
        match self.0[..] {
            [(lo, hi)] if hi == lo + 1 => Some(lo),
            _ => None,
        }
    }

    pub fn from_class(c: &ClassUnicode) -> Set {
        let v: Vec<_> = c
            .ranges()
            .iter()
            .map(|r| (r.start() as u32, r.end() as u32 + 1))
            .collect();
        // regex-syntax splits ranges at the surrogate gap; keep them split.
        Set(v)
    }

    pub fn to_class(&self) -> ClassUnicode {
        let mut c = ClassUnicode::empty();
        for &(lo, hi) in &self.0 {
            let hi = hi.min(SCALARS);
            for (lo, hi) in [(lo, hi.min(0xD800)), (lo.max(0xE000), hi)] {
                if lo < hi
                    && let (Some(a), Some(b)) = (char::from_u32(lo), char::from_u32(hi - 1))
                {
                    c.push(ClassUnicodeRange::new(a, b));
                }
            }
        }
        c
    }

    pub fn fold_ascii(&self) -> Set {
        let mut v = self.0.clone();
        for c in 65..91 {
            if self.contains(c) {
                v.push((c + 32, c + 33));
            } else if self.contains(c + 32) {
                v.push((c, c + 1));
            }
        }
        Set::from_ranges(&v)
    }

    /// Closure under Unicode simple case folding.
    pub fn fold_unicode(&self) -> Set {
        if let Some(c) = self.single().filter(|c| *c < 128) {
            let folded = Set::one(c).fold_ascii();
            return match c | 32 {
                0x73 => folded.union(&Set::one(0x17F)),
                0x6B => folded.union(&Set::one(0x212A)),
                _ => folded,
            };
        }
        let mut c = self.to_class();
        c.case_fold_simple();
        self.union(&Set::from_class(&c))
    }
}

/// Resolves class syntax such as `\w` or `\p{Greek}` with the regex-syntax tables.
pub fn class(syntax: &str) -> Option<Set> {
    let hir = regex_syntax::Parser::new().parse(syntax).ok()?;
    match hir.kind() {
        HirKind::Class(regex_syntax::hir::Class::Unicode(c)) => Some(Set::from_class(c)),
        HirKind::Literal(l) => std::str::from_utf8(&l.0)
            .ok()?
            .chars()
            .next()
            .map(|c| Set::one(c as u32)),
        _ => None,
    }
}

/// The set a property name denotes. Names that could escape the braces are rejected up front.
pub fn property(name: &str) -> Option<Set> {
    if name.is_empty() || name.contains(['{', '}', '\\', '^', '!']) {
        return None;
    }
    class(&format!("\\p{{{name}}}")).filter(|s| !s.is_empty())
}

pub fn ascii_word() -> Set {
    Set(vec![(48, 58), (65, 91), (95, 96), (97, 123)])
}

pub fn ascii_space() -> Set {
    Set(vec![(9, 14), (32, 33)])
}

pub fn posix(name: &[u8]) -> Option<Set> {
    Some(Set(match name {
        b"digit" => vec![(48, 58)],
        b"space" => vec![(9, 14), (32, 33)],
        b"word" => vec![(48, 58), (65, 91), (95, 96), (97, 123)],
        b"ascii" => vec![(0, 128)],
        b"lower" => vec![(97, 123)],
        b"upper" => vec![(65, 91)],
        b"graph" => vec![(33, 127)],
        b"print" => vec![(32, 127)],
        b"alnum" => vec![(48, 58), (65, 91), (97, 123)],
        b"alpha" => vec![(65, 91), (97, 123)],
        b"blank" => vec![(9, 10), (32, 33)],
        b"cntrl" => vec![(0, 32), (127, 128)],
        b"punct" => vec![(33, 48), (58, 65), (91, 97), (123, 127)],
        b"xdigit" => vec![(48, 58), (65, 71), (97, 103)],
        _ => return None,
    }))
}

/// PCRE2 with UCP reads POSIX classes as Unicode properties.
pub fn posix_ucp(name: &[u8]) -> Option<Set> {
    let u = |names: &[&str]| {
        names
            .iter()
            .filter_map(|n| property(n))
            .fold(Set::default(), |a, b| a.union(&b))
    };
    Some(match name {
        b"alpha" => u(&["L"]),
        b"alnum" => u(&["L", "N"]),
        b"ascii" => Set::range(0, 128),
        b"blank" => pcre_hspace(true),
        b"cntrl" => u(&["Cc"]),
        b"digit" => u(&["Nd"]),
        b"graph" => pcre_graph(),
        b"print" => pcre_graph().union(&u(&["Zs"])),
        b"lower" => u(&["Ll"]),
        b"upper" => u(&["Lu"]),
        b"punct" => u(&["P"]).union(&posix(b"punct")?),
        b"space" => class(r"\s")?,
        b"word" => pcre_word(),
        b"xdigit" => u(&["Hex_Digit"]),
        _ => return None,
    })
}

fn pcre_graph() -> Set {
    let all = ["L", "M", "N", "P", "S", "Cf"]
        .iter()
        .filter_map(|n| property(n))
        .fold(Set::default(), |a, b| a.union(&b));
    all.difference(&Set(vec![
        (0x061C, 0x061D),
        (0x180E, 0x180F),
        (0x2066, 0x206A),
    ]))
}

pub fn pcre_word() -> Set {
    ["L", "Mn", "N", "Pc"]
        .iter()
        .filter_map(|n| property(n))
        .fold(Set::default(), |a, b| a.union(&b))
}

pub fn pcre_hspace(unicode: bool) -> Set {
    let mut v = vec![(9, 10), (32, 33)];
    if unicode {
        v.extend([
            (160, 161),
            (5760, 5761),
            (6158, 6159),
            (8192, 8203),
            (8239, 8240),
            (8287, 8288),
            (12288, 12289),
        ]);
    }
    Set(v)
}

pub fn pcre_vspace(unicode: bool) -> Set {
    let mut v = vec![(10, 14)];
    if unicode {
        v.extend([(133, 134), (8232, 8234)]);
    }
    Set(v)
}
