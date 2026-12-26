//! Exclude globs: `*`, `**`, `?`, `[...]`, `\` escapes, and bounded `{a,b}` expansion over bytes.

const MAX_VARIANTS: usize = 256;
const MAX_BYTES: usize = 65_536;
const MAX_PASSES: usize = 32;

pub struct Glob {
    pattern: Vec<u8>,
    negated: bool,
    dir_only: bool,
    anchored: bool,
    /// Expanded alternatives when the pattern has a brace, otherwise empty.
    variants: Vec<Vec<u8>>,
}

impl Glob {
    pub fn parse(text: &str) -> Glob {
        let mut b = text.as_bytes();
        let negated = b.first() == Some(&b'!');
        if negated {
            b = &b[1..];
        }
        let dir_only = b.last() == Some(&b'/');
        if dir_only {
            b = &b[..b.len() - 1];
        }
        let lead = b.first() == Some(&b'/');
        let brace = b.contains(&b'{');
        if lead && !brace {
            b = &b[1..];
        }
        Glob {
            anchored: lead || b.contains(&b'/'),
            pattern: b.to_vec(),
            negated,
            dir_only,
            variants: if brace { expand(b) } else { vec![] },
        }
    }

    fn matches(&self, parent: &[u8], name: &[u8], is_dir: bool, buf: &mut Vec<u8>) -> bool {
        if self.pattern.is_empty() || (self.dir_only && !is_dir) {
            return false;
        }
        if !self.anchored {
            return if self.variants.is_empty() {
                path_match(&self.pattern, name)
            } else {
                self.variants.iter().any(|v| path_match(v, name))
            };
        }
        buf.clear();
        buf.extend_from_slice(parent);
        if !parent.is_empty() {
            buf.push(b'/');
        }
        let leaf = buf.len();
        buf.extend_from_slice(name);
        if self.variants.is_empty() {
            return path_match(&self.pattern, buf);
        }
        // Each alternative decides for itself whether it is anchored or directory-only.
        self.variants.iter().any(|v| {
            let mut v = &v[..];
            let mut dir_only = self.dir_only;
            if !dir_only && v.last() == Some(&b'/') {
                dir_only = true;
                v = &v[..v.len() - 1];
            }
            if dir_only && !is_dir {
                return false;
            }
            let lead = v.first() == Some(&b'/');
            if lead {
                v = &v[1..];
            }
            if v.is_empty() || odd_backslashes(v) {
                return false;
            }
            let from = if lead || v.contains(&b'/') { 0 } else { leaf };
            path_match(v, &buf[from..])
        })
    }
}

/// Whether the globs exclude `parent/name`. The last matching glob wins; `!G` re-includes.
pub fn excluded(
    globs: &[Glob],
    parent: &[u8],
    name: &[u8],
    is_dir: bool,
    buf: &mut Vec<u8>,
) -> bool {
    globs
        .iter()
        .rev()
        .find(|g| g.matches(parent, name, is_dir, buf))
        .is_some_and(|g| !g.negated)
}

fn odd_backslashes(p: &[u8]) -> bool {
    p.iter().rev().take_while(|b| **b == b'\\').count() % 2 == 1
}

/// End of a `[:name:]` token whose name starts at `from`: `(name_end, next)`.
fn posix_span(p: &[u8], from: usize) -> Option<(usize, usize)> {
    let mut j = from;
    while j + 1 < p.len() {
        if p[j] == b':' && p[j + 1] == b']' {
            return Some((j, j + 2));
        }
        if p[j] == b']' {
            return None;
        }
        j += 1;
    }
    None
}

fn posix_has(name: &[u8], b: u8) -> bool {
    match name {
        b"alnum" => b.is_ascii_alphanumeric(),
        b"alpha" => b.is_ascii_alphabetic(),
        b"ascii" => b.is_ascii(),
        b"blank" => b == b' ' || b == b'\t',
        b"cntrl" => b.is_ascii_control(),
        b"digit" => b.is_ascii_digit(),
        b"graph" => b.is_ascii_graphic(),
        b"lower" => b.is_ascii_lowercase(),
        b"print" => b.is_ascii_graphic() || b == b' ',
        b"punct" => b.is_ascii_punctuation(),
        b"space" => matches!(b, b' ' | 9..=13),
        b"upper" => b.is_ascii_uppercase(),
        b"word" => b.is_ascii_alphanumeric() || b == b'_',
        b"xdigit" => b.is_ascii_hexdigit(),
        _ => false,
    }
}

enum Class {
    /// No closing `]`: the `[` is a literal.
    Literal,
    /// Offset after the class, and whether the byte matched.
    Closed(usize, bool),
}

/// Reads the class opening at `open`, testing `b` against it.
fn class(p: &[u8], open: usize, b: u8) -> Class {
    let mut i = open + 1;
    let negate = matches!(p.get(i), Some(b'!' | b'^'));
    if negate {
        i += 1;
    }
    let (mut first, mut found, mut bad) = (true, false, false);
    let take = |i: &mut usize| {
        if p[*i] == b'\\' && *i + 1 < p.len() {
            *i += 1;
        }
        *i += 1;
        p[*i - 1]
    };
    while i < p.len() {
        if !first && p[i] == b']' {
            return Class::Closed(i + 1, !bad && b != b'/' && found != negate);
        }
        first = false;
        if p[i] == b'['
            && p.get(i + 1) == Some(&b':')
            && let Some((end, next)) = posix_span(p, i + 2)
        {
            found |= posix_has(&p[i + 2..end], b);
            i = next;
            continue;
        }
        let lo = take(&mut i);
        if i + 1 < p.len() && p[i] == b'-' && p[i + 1] != b']' {
            i += 1;
            let hi = take(&mut i);
            bad |= lo > hi;
            found |= (lo..=hi).contains(&b);
        } else {
            found |= lo == b;
        }
    }
    Class::Literal
}

/// Offset just past the class at `open`, or past the `[` alone when it never closes.
fn skip_class(p: &[u8], open: usize) -> usize {
    match class(p, open, 0) {
        Class::Closed(next, _) => next,
        Class::Literal => open + 1,
    }
}

/// End of the pattern segment starting at `from`; a `/` inside a class does not end it.
fn pattern_segment(p: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < p.len() {
        match p[i] {
            b'/' => return i,
            b'[' => i = skip_class(p, i),
            b'\\' if p.get(i + 1).is_some_and(|b| *b != b'/') => i += 2,
            _ => i += 1,
        }
    }
    p.len()
}

fn text_segment(t: &[u8], from: usize) -> usize {
    t[from..]
        .iter()
        .position(|b| *b == b'/')
        .map_or(t.len(), |n| from + n)
}

/// Matches whole paths by segment: `*` stays inside one, `**` absorbs any number of them.
fn path_match(p: &[u8], t: &[u8]) -> bool {
    let (mut ps, mut ts) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    loop {
        if ps >= p.len() {
            if ts >= t.len() {
                return true;
            }
        } else {
            let pe = pattern_segment(p, ps);
            let te = text_segment(t, ts);
            let (p_last, t_last) = (pe >= p.len(), te >= t.len());
            if &p[ps..pe] == b"**" {
                if p_last {
                    return true;
                }
                star = Some((pe + 1, ts));
                ps = pe + 1;
                continue;
            }
            // `a\/b` escapes the slash, which still separates segments.
            let cut = if !p_last && odd_backslashes(&p[ps..pe]) {
                pe - 1
            } else {
                pe
            };
            if p_last == t_last && segment_match(&p[ps..cut], &t[ts..te]) {
                if p_last {
                    return true;
                }
                ps = pe + 1;
                ts = te + 1;
                continue;
            }
        }
        let Some((sp, st)) = star else { return false };
        let se = text_segment(t, st);
        if se >= t.len() {
            return false;
        }
        star = Some((sp, se + 1));
        ps = sp;
        ts = se + 1;
    }
}

fn segment_match(p: &[u8], t: &[u8]) -> bool {
    let (mut i, mut j) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    loop {
        if i < p.len() && p[i] == b'*' {
            while i < p.len() && p[i] == b'*' {
                i += 1;
            }
            if i == p.len() {
                return true;
            }
            star = Some((i, j));
            continue;
        }
        let step = match (p.get(i), t.get(j)) {
            (None, None) => return true,
            (Some(b'?'), Some(_)) => Some(i + 1),
            (Some(b'\\'), Some(b)) => match p.get(i + 1) {
                // A trailing escape names no byte, so nothing can match.
                None => return false,
                Some(c) => (c == b).then_some(i + 2),
            },
            (Some(b'['), Some(b)) => match class(p, i, *b) {
                Class::Closed(next, true) => Some(next),
                Class::Closed(_, false) => None,
                Class::Literal => (*b == b'[').then_some(i + 1),
            },
            (Some(c), Some(b)) => (c == b).then_some(i + 1),
            _ => None,
        };
        if let Some(next) = step {
            i = next;
            j += 1;
            continue;
        }
        match star {
            Some((si, sj)) if sj < t.len() => {
                star = Some((si, sj + 1));
                i = si;
                j = sj + 1;
            }
            _ => return false,
        }
    }
}

/// The first balanced `{...}` with at least one non-empty alternative.
fn brace_group(s: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'[' => {
                i = skip_class(s, i);
                continue;
            }
            b'{' => {
                let (mut depth, mut j, mut seg, mut full) = (1, i + 1, i + 1, false);
                while j < s.len() {
                    match s[j] {
                        b'\\' => {
                            j += 2;
                            continue;
                        }
                        b'[' => {
                            j = skip_class(s, j);
                            continue;
                        }
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                if full || j > seg {
                                    return Some((i, j));
                                }
                                break;
                            }
                        }
                        b',' if depth == 1 => {
                            full |= j > seg;
                            seg = j + 1;
                        }
                        _ => {}
                    }
                    j += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Top-level alternatives; empty ones are dropped, like ripgrep's globset.
fn alternatives(s: &[u8]) -> Vec<&[u8]> {
    let (mut out, mut depth, mut start, mut i) = (vec![], 0, 0, 0);
    while i < s.len() {
        match s[i] {
            b'\\' => {
                i = (i + 2).min(s.len());
                continue;
            }
            b'[' => {
                i = skip_class(s, i);
                continue;
            }
            b'{' => depth += 1,
            b'}' if depth > 0 => depth -= 1,
            b',' if depth == 0 => {
                if i > start {
                    out.push(&s[start..i]);
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if s.len() > start {
        out.push(&s[start..]);
    }
    out
}

fn expand(p: &[u8]) -> Vec<Vec<u8>> {
    let mut cur = vec![p.to_vec()];
    for _ in 0..MAX_PASSES {
        let total = cur.len();
        let mut left: usize = cur.iter().map(Vec::len).sum();
        let (mut next, mut bytes) = (Vec::<Vec<u8>>::new(), 0);
        let (mut expanded, mut capped) = (false, false);
        for (idx, item) in cur.iter().enumerate() {
            left -= item.len();
            let group = if capped { None } else { brace_group(item) };
            if let Some((open, close)) = group {
                let alts = alternatives(&item[open + 1..close]);
                let frame = open + item.len() - close - 1;
                let grow: usize = alts.iter().map(|a| frame + a.len()).sum();
                if next.len() + alts.len() + (total - idx - 1) <= MAX_VARIANTS
                    && bytes + grow + left <= MAX_BYTES
                {
                    bytes += grow;
                    for a in alts {
                        next.push([&item[..open], a, &item[close + 1..]].concat());
                    }
                    expanded = true;
                    continue;
                }
                capped = true;
            }
            bytes += item.len();
            next.push(item.clone());
        }
        cur = next;
        if !expanded || capped {
            break;
        }
    }
    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(glob: &str, parent: &str, name: &str, is_dir: bool) -> bool {
        excluded(
            &[Glob::parse(glob)],
            parent.as_bytes(),
            name.as_bytes(),
            is_dir,
            &mut vec![],
        )
    }

    #[test]
    fn unanchored_globs_match_the_leaf() {
        assert!(hit("*.rs", "a/b", "x.rs", false));
        assert!(!hit("*.rs", "", "x.rsx", false));
        assert!(hit("a?c", "", "abc", false));
        assert!(hit("[[:digit:]-]x", "", "-x", false));
        assert!(hit("[!a-c]", "", "d", false));
        assert!(!hit("[z-a]", "", "m", false));
        assert!(hit("[x", "", "[x", false));
        assert!(hit(r"\*", "", "*", false));
        assert!(!hit("t/", "", "t", false));
        assert!(hit("t/", "", "t", true));
    }

    #[test]
    fn slashes_anchor_to_the_root() {
        assert!(hit("/a", "", "a", false));
        assert!(!hit("/a", "b", "a", false));
        assert!(hit("a/**/z", "a", "z", false));
        assert!(hit("a/**/z", "a/b/c", "z", false));
        assert!(hit("**/z", "q", "z", false));
        assert!(!hit("a/*", "a/b", "c", false));
        assert!(hit("a/**", "a/b", "c", false));
    }

    #[test]
    fn braces_expand_and_later_globs_win() {
        assert!(hit("*.{rs,to{ml,x}}", "", "a.tox", false));
        assert!(hit("{}", "", "{}", false));
        assert!(hit("{a/b,c}", "a", "b", false));
        assert!(hit("{a/b,c}", "x", "c", false));
        let g = [Glob::parse("*.log"), Glob::parse("!keep.log")];
        assert!(!excluded(&g, b"", b"keep.log", false, &mut vec![]));
        assert!(excluded(&g, b"", b"b.log", false, &mut vec![]));
    }

    #[test]
    fn expansion_is_bounded() {
        let v = expand("{a,b}".repeat(20).as_bytes());
        assert!(v.len() <= MAX_VARIANTS);
    }
}
