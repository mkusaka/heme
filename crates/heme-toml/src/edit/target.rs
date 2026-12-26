//! Finding existing entries without a tree (`scan_fast_targets` in `edit/sections.blood`).
use super::{Op, Splice, apply, prepare};
use crate::cst::{bare_scalar_end, quoted_end};
use crate::fmt::bare_header;
use crate::parse::{self, is_simple};
use crate::path::{self, Seg};
use crate::text::{Error, Spec, bare_end, is_bare, skip_ws};
use std::ops::Range;

/// More targets than bits in a mask are left to the tree.
const MAX_TARGETS: usize = 64;

/// A bare key in the root, in `[section]`, or in one element of `[[section]]`.
pub struct Target {
    section: String,
    leaf: String,
    element: Option<usize>,
    pub found: Range<usize>,
}

impl Target {
    pub fn new(path: &[Seg]) -> Option<Target> {
        let bare = |seg: &Seg| match seg {
            Seg::Key(k) if !k.is_empty() && k.bytes().all(is_bare) => Some(k.clone()),
            _ => None,
        };
        let (leaf, mut parents) = path.split_last()?;
        let mut element = None;
        if let [rest @ .., Seg::Index(i)] = parents
            && !rest.is_empty()
        {
            element = Some(usize::try_from(*i).ok()?);
            parents = rest;
        }
        let section: Option<Vec<String>> = parents.iter().map(bare).collect();
        Some(Target {
            section: section?.join("."),
            leaf: bare(leaf)?,
            element,
            found: 0..0,
        })
    }

    fn is_same(&self, o: &Target) -> bool {
        self.element == o.element && self.section == o.section && self.leaf == o.leaf
    }
}

/// The end of the valid value at `at`.
fn value_end(s: &[u8], at: usize) -> usize {
    match s[at] {
        b'"' | b'\'' => return quoted_end(s, at),
        b'[' | b'{' => {}
        _ => return bare_scalar_end(s, at),
    }
    let mut depth = 1;
    let mut i = at + 1;
    while i < s.len() && depth > 0 {
        match s[i] {
            b'[' | b'{' => depth += 1,
            b']' | b'}' => depth -= 1,
            b'"' | b'\'' => {
                i = quoted_end(s, i);
                continue;
            }
            b'#' => i += memchr::memchr(b'\n', &s[i..]).unwrap_or(s.len() - i - 1),
            _ => {}
        }
        i += 1;
    }
    i
}

fn next_line(s: &[u8], at: usize) -> usize {
    memchr::memchr(b'\n', &s[at..]).map_or(s.len(), |n| at + n + 1)
}

fn bits(mut mask: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let i = mask.trailing_zeros() as usize;
        mask &= mask.wrapping_sub(1);
        (i < 64).then_some(i)
    })
}

/// Fills in where the targets are: their values, or their whole lines. False when one is missing
/// or when the document is not simple enough to be sure. Its line endings are LF.
pub fn find(s: &[u8], targets: &mut [Target], lines: bool) -> bool {
    if targets.is_empty() || targets.len() > MAX_TARGETS {
        return false;
    }
    let mask = |want: &dyn Fn(&Target) -> bool| {
        let hits = targets.iter().enumerate().filter(|t| want(t.1));
        hits.fold(0u64, |m, (i, _)| m | 1 << i)
    };
    let all = mask(&|_| true);
    let elements = mask(&|t| t.element.is_some());
    let dotted = mask(&|t| t.section.contains('.'));
    // The targets of the current section, and those still to be found.
    let mut active = mask(&|t| t.element.is_none() && t.section.is_empty());
    let mut missing = all;
    let mut seen = [0; MAX_TARGETS];
    let mut at = 0;
    while at < s.len() {
        let line = at;
        at = skip_ws(s, at);
        match s.get(at) {
            None => return false,
            Some(b'\n') => {
                at += 1;
                continue;
            }
            Some(b'#') => {
                at = next_line(s, at);
                continue;
            }
            Some(b'[') => {
                active = 0;
                let Some((array, key, end)) = bare_header(s, at) else {
                    if s.get(at + 1) == Some(&b'[') {
                        return false;
                    }
                    at = next_line(s, at);
                    continue;
                };
                let name = &s[key];
                // The path of a target may go through this array.
                let through = |t: &Target| {
                    let rest = t.section.as_bytes().strip_prefix(name);
                    rest.is_some_and(|r| r.first() == Some(&b'.'))
                };
                if array && bits(dotted).any(|i| through(&targets[i])) {
                    return false;
                }
                for i in bits(missing & if array { elements } else { !elements }) {
                    if targets[i].section.as_bytes() == name {
                        if !array || targets[i].element == Some(seen[i]) {
                            active |= 1 << i;
                        }
                        seen[i] += 1;
                    }
                }
                at = next_line(s, end);
                continue;
            }
            Some(_) => {}
        }
        let from = at;
        let mut to = match s[from] {
            b'"' | b'\'' => quoted_end(s, from),
            b if is_bare(b) => bare_end(s, from),
            _ => return false,
        };
        let mut single = is_bare(s[from]);
        while single && s.get(to) == Some(&b'.') || !single && is_dot_then_bare(s, from, to) {
            single = false;
            to = bare_end(s, to + 1);
        }
        let equals = skip_ws(s, to);
        if s.get(equals) != Some(&b'=') {
            return false;
        }
        let value = skip_ws(s, equals + 1);
        if value >= s.len() {
            return false;
        }
        let end = value_end(s, value);
        if !matches!(s.get(end), None | Some(b'\n' | b' ' | b'\t' | b'#')) {
            return false;
        }
        at = next_line(s, end);
        if active != 0 && single {
            for i in bits(active) {
                if targets[i].leaf.as_bytes() == &s[from..to] {
                    targets[i].found = if lines { line..at } else { value..end };
                    active &= !(1 << i);
                    missing &= !(1 << i);
                    if missing == 0 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Whether another segment follows in a dotted key that starts bare.
fn is_dot_then_bare(s: &[u8], from: usize, to: usize) -> bool {
    is_bare(s[from]) && s.get(to) == Some(&b'.') && s.get(to + 1).is_some_and(|b| is_bare(*b))
}

/// Replaces the values of existing keys, if `ops` do nothing else. The first operation is checked
/// here; mistakes in others, and everything unusual, are left to the caller.
pub fn replace_all(src: &str, ops: &[Op], spec: Spec) -> Result<Option<String>, Error> {
    let mut targets: Vec<Target> = Vec::with_capacity(ops.len());
    let mut values = Vec::with_capacity(ops.len());
    let mut simple = true;
    for op in ops {
        let Op::Set {
            path,
            value,
            string,
        } = op
        else {
            return Ok(None);
        };
        let read = path::parse(path, spec).and_then(|p| Ok((p, prepare(value, *string, spec)?)));
        let (path, value) = match read {
            Ok(r) => r,
            Err(e) if targets.is_empty() => return Err(e),
            Err(_) => return Ok(None),
        };
        let Some(target) = Target::new(&path) else {
            return Ok(None);
        };
        if targets.iter().any(|t| t.is_same(&target)) {
            return Ok(None);
        }
        simple &= is_simple(value.as_bytes());
        targets.push(target);
        values.push(value);
    }
    if !find(src.as_bytes(), &mut targets, false) {
        return Ok(None);
    }
    let edits = targets.into_iter().zip(values).map(|(t, text)| Splice {
        range: t.found,
        text,
    });
    let next = apply(src, edits.collect());
    // A plain scalar for a value cannot make the document invalid.
    let valid = simple || parse::check(next.as_bytes(), spec).is_ok();
    Ok(valid.then_some(next))
}
