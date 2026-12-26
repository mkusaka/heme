//! The glob dialect shared by `-g`, `-E` and ignore rules: `*` and `?` stay inside a path
//! segment, `**` spans whole segments, classes follow POSIX, and matching never backtracks
//! further than the last star.

const MAX_VARIANTS: usize = 256;
const MAX_BRACE_BYTES: usize = 65_536;
const MAX_PASSES: usize = 32;

fn lower(b: u8, fold: bool) -> u8 {
    if fold { b.to_ascii_lowercase() } else { b }
}

/// Whether `p` ends in an unescaped backslash.
pub fn dangling_escape(p: &[u8]) -> bool {
    p.iter().rev().take_while(|b| **b == b'\\').count() % 2 == 1
}

/// The `[:name:]` token whose name starts at `from`: the name's end and the offset past `:]`.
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

fn posix_holds(name: &[u8], b: u8, fold: bool) -> bool {
    match name {
        b"alnum" => b.is_ascii_alphanumeric(),
        b"alpha" => b.is_ascii_alphabetic(),
        b"ascii" => b.is_ascii(),
        b"blank" => b == b' ' || b == b'\t',
        b"cntrl" => b.is_ascii_control(),
        b"digit" => b.is_ascii_digit(),
        b"graph" => b.is_ascii_graphic(),
        b"lower" => b.is_ascii_lowercase() || fold && b.is_ascii_uppercase(),
        b"print" => b.is_ascii_graphic() || b == b' ',
        b"punct" => b.is_ascii_punctuation(),
        b"space" => matches!(b, 9..=13 | b' '),
        b"upper" => b.is_ascii_uppercase() || fold && b.is_ascii_lowercase(),
        b"word" => b.is_ascii_alphanumeric() || b == b'_',
        b"xdigit" => b.is_ascii_hexdigit(),
        _ => false,
    }
}

/// The offset past the class opened at `open`, or `open + 1` when it never closes.
fn skip_class(p: &[u8], open: usize) -> usize {
    let mut i = open + 1;
    if i < p.len() && matches!(p[i], b'!' | b'^') {
        i += 1;
    }
    let mut first = true;
    while i < p.len() {
        if p[i] == b'['
            && p.get(i + 1) == Some(&b':')
            && let Some((_, next)) = posix_span(p, i + 2)
        {
            i = next;
            first = false;
            continue;
        }
        if !first && p[i] == b']' {
            return i + 1;
        }
        first = false;
        i += if p[i] == b'\\' && i + 1 < p.len() {
            2
        } else {
            1
        };
        if i + 1 < p.len() && p[i] == b'-' && p[i + 1] != b']' {
            i += 1;
            i += if p[i] == b'\\' && i + 1 < p.len() {
                2
            } else {
                1
            };
        }
    }
    open + 1
}

enum Step {
    /// The class never closes, so its `[` is an ordinary byte.
    Literal,
    Matched(usize),
    Miss,
}

fn match_class(p: &[u8], open: usize, b: u8, fold: bool) -> Step {
    let mut i = open + 1;
    let negate = matches!(p.get(i), Some(b'!' | b'^'));
    if negate {
        i += 1;
    }
    let (mut first, mut found, mut bad_range) = (true, false, false);
    while i < p.len() {
        if !first && p[i] == b']' {
            let ok = !bad_range && b != b'/' && found != negate;
            return if ok { Step::Matched(i + 1) } else { Step::Miss };
        }
        first = false;
        if p[i] == b'['
            && p.get(i + 1) == Some(&b':')
            && let Some((end, next)) = posix_span(p, i + 2)
        {
            found |= posix_holds(&p[i + 2..end], b, fold);
            i = next;
            continue;
        }
        let mut take = || {
            let esc = p[i] == b'\\' && i + 1 < p.len();
            let v = p[i + usize::from(esc)];
            i += 1 + usize::from(esc);
            v
        };
        let lo = take();
        if i + 1 < p.len() && p[i] == b'-' && p[i + 1] != b']' {
            i += 1;
            let esc = p[i] == b'\\' && i + 1 < p.len();
            let hi = p[i + usize::from(esc)];
            i += 1 + usize::from(esc);
            bad_range |= lo > hi;
            let alt = if fold && b.is_ascii_alphabetic() {
                b ^ 32
            } else {
                b
            };
            found |= (lo..=hi).contains(&b) || (lo..=hi).contains(&alt);
        } else {
            found |= lower(b, fold) == lower(lo, fold);
        }
    }
    Step::Literal
}

/// Matches one path segment.
fn segment(p: &[u8], t: &[u8], fold: bool) -> bool {
    let (mut pi, mut ti) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    loop {
        if p.get(pi) == Some(&b'*') {
            while p.get(pi) == Some(&b'*') {
                pi += 1;
            }
            if pi == p.len() {
                return true;
            }
            star = Some((pi, ti));
            continue;
        }
        if pi == p.len() && ti == t.len() {
            return true;
        }
        if pi < p.len() && ti < t.len() {
            let (c, b) = (p[pi], t[ti]);
            let next = match c {
                b'?' => Some(pi + 1),
                b'\\' => match p.get(pi + 1) {
                    None => return false,
                    Some(e) => (lower(*e, fold) == lower(b, fold)).then_some(pi + 2),
                },
                b'[' => match match_class(p, pi, b, fold) {
                    Step::Matched(next) => Some(next),
                    Step::Literal if b == b'[' => Some(pi + 1),
                    _ => None,
                },
                _ => (lower(c, fold) == lower(b, fold)).then_some(pi + 1),
            };
            if let Some(next) = next {
                pi = next;
                ti += 1;
                continue;
            }
        }
        match &mut star {
            Some((sp, at)) if *at < t.len() => {
                *at += 1;
                (pi, ti) = (*sp, *at);
            }
            _ => return false,
        }
    }
}

/// Matches a brace-free pattern against a single leaf name.
pub fn leaf(p: &[u8], t: &[u8], fold: bool) -> bool {
    if !fold {
        // Literal edges reject most names before the general matcher runs.
        if let [b'*', rest @ ..] = p
            && !rest.iter().any(|b| b"*?[]\\".contains(b))
        {
            return t.ends_with(rest);
        }
        if let Some(f) = p.first()
            && !b"*?[\\".contains(f)
            && t.first() != Some(f)
        {
            return false;
        }
    }
    segment(p, t, fold)
}

/// Where the pattern segment starting at `from` ends: a `/` outside any closed class.
fn segment_end(p: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < p.len() {
        i = match p[i] {
            b'/' => return i,
            b'[' => skip_class(p, i),
            b'\\' if i + 1 < p.len() && p[i + 1] != b'/' => i + 2,
            _ => i + 1,
        };
    }
    p.len()
}

/// Matches a brace-free pattern against a whole path.
pub fn path(p: &[u8], t: &[u8], fold: bool) -> bool {
    let (pn, tn) = (p.len(), t.len());
    let (mut ps, mut ts) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    let end_of = |at: usize| at + memchr::memchr(b'/', &t[at..]).unwrap_or(tn - at);
    loop {
        if ps >= pn {
            if ts >= tn {
                return true;
            }
        } else {
            let pe = segment_end(p, ps);
            if &p[ps..pe] == b"**" {
                if pe >= pn {
                    return true;
                }
                ps = pe + 1;
                star = Some((ps, ts));
                continue;
            }
            let te = end_of(ts.min(tn));
            let mut seg = &p[ps..pe];
            if pe < pn && dangling_escape(seg) {
                seg = &seg[..seg.len() - 1];
            }
            if (pe >= pn) == (te >= tn) && segment(seg, &t[ts.min(tn)..te], fold) {
                if pe >= pn {
                    return true;
                }
                (ps, ts) = (pe + 1, te + 1);
                continue;
            }
        }
        let Some((sp, st)) = &mut star else {
            return false;
        };
        let se = end_of(*st);
        if se >= tn {
            return false;
        }
        *st = se + 1;
        (ps, ts) = (*sp, *st);
    }
}

/// The first brace group outside a class with a non-empty alternative, as `(open, close)`.
fn brace_group(s: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'\\' => i += 1,
            b'[' => {
                i = skip_class(s, i);
                continue;
            }
            b'{' => {
                let (mut depth, mut j, mut lo, mut some) = (1, i + 1, i + 1, false);
                while j < s.len() {
                    match s[j] {
                        b'\\' => j += 1,
                        b'[' => {
                            j = skip_class(s, j);
                            continue;
                        }
                        b'{' => depth += 1,
                        b'}' => {
                            depth -= 1;
                            if depth == 0 {
                                if some || j > lo {
                                    return Some((i, j));
                                }
                                break;
                            }
                        }
                        b',' if depth == 1 => {
                            some |= j > lo;
                            lo = j + 1;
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

/// The non-empty top-level alternatives of a brace group's body.
fn alternatives(s: &[u8]) -> Vec<&[u8]> {
    let (mut out, mut depth, mut lo, mut i) = (vec![], 0u32, 0, 0);
    while i < s.len() {
        match s[i] {
            b'\\' => i += 1,
            b'[' => {
                i = skip_class(s, i);
                continue;
            }
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(&s[lo..i]);
                lo = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(&s[lo..]);
    out.retain(|a| !a.is_empty());
    out
}

/// Expands `{a,b}` groups, bounded in variants and bytes; a group past a bound stays literal.
pub fn expand(p: &[u8]) -> Vec<Vec<u8>> {
    let mut cur = vec![p.to_vec()];
    if !p.contains(&b'{') {
        return cur;
    }
    for _ in 0..MAX_PASSES {
        let mut next: Vec<Vec<u8>> = vec![];
        let mut left: usize = cur.iter().map(Vec::len).sum();
        let (mut bytes, mut expanded, mut capped) = (0, false, false);
        let total = cur.len();
        for (idx, item) in cur.into_iter().enumerate() {
            left -= item.len();
            let group = if capped { None } else { brace_group(&item) };
            if let Some((open, close)) = group {
                let alts = alternatives(&item[open + 1..close]);
                let frame = item.len() - (close - open + 1);
                let grow: usize = alts.iter().map(|a| a.len() + frame).sum();
                if next.len() + alts.len() + (total - idx - 1) <= MAX_VARIANTS
                    && bytes + grow + left <= MAX_BRACE_BYTES
                {
                    bytes += grow;
                    next.extend(
                        alts.iter()
                            .map(|a| [&item[..open], *a, &item[close + 1..]].concat()),
                    );
                    expanded = true;
                    continue;
                }
                capped = true;
            }
            bytes += item.len();
            next.push(item);
        }
        cur = next;
        if !expanded || capped {
            break;
        }
    }
    cur
}

/// A `-g` pattern compiled once: its brace variants, matched against a leaf or a whole path.
pub struct Matcher {
    variants: Vec<Vec<u8>>,
    fold: bool,
}

impl Matcher {
    pub fn new(p: &[u8], fold: bool) -> Self {
        Matcher {
            variants: expand(p),
            fold,
        }
    }

    pub fn is_match(&self, t: &[u8]) -> bool {
        self.variants.iter().any(|v| path(v, t, self.fold))
    }
}

/// One `-E` exclusion.
pub struct Exclude {
    variants: Vec<(Vec<u8>, bool, bool)>,
    negated: bool,
}

impl Exclude {
    pub fn new(text: &[u8]) -> Self {
        let negated = text.first() == Some(&b'!');
        let mut body = &text[usize::from(negated)..];
        let mut dir_only = false;
        if let [head @ .., b'/'] = body {
            (body, dir_only) = (head, true);
        }
        let anchored_outside = body.first() == Some(&b'/') || body.contains(&b'/');
        let variants = if body.contains(&b'{') && anchored_outside {
            expand(body)
                .into_iter()
                .filter_map(|v| normalize(&v, dir_only))
                .collect()
        } else {
            let anchored = anchored_outside;
            let body = body.strip_prefix(b"/").unwrap_or(body);
            if body.is_empty() {
                vec![]
            } else {
                expand(body)
                    .into_iter()
                    .map(|v| (v, dir_only, anchored))
                    .collect()
            }
        };
        Exclude { variants, negated }
    }

    fn is_match(&self, rel: &[u8], name: &[u8], dir: bool) -> bool {
        self.variants.iter().any(|(p, dir_only, anchored)| {
            (dir || !dir_only)
                && if *anchored {
                    path(p, rel, false)
                } else {
                    leaf(p, name, false)
                }
        })
    }
}

/// Strips a variant's own `/` edges: `(pattern, directories only, anchored)`.
pub fn normalize(v: &[u8], dir_only: bool) -> Option<(Vec<u8>, bool, bool)> {
    let (mut v, mut dir_only) = (v, dir_only);
    if !dir_only && let [head @ .., b'/'] = v {
        (v, dir_only) = (head, true);
    }
    let lead = v.first() == Some(&b'/');
    if lead {
        v = &v[1..];
    }
    if v.is_empty() || dangling_escape(v) {
        return None;
    }
    let anchored = lead || v.contains(&b'/');
    Some((v.to_vec(), dir_only, anchored))
}

/// Whether the last matching exclusion shuts out the entry at `rel`, whose leaf is `name`.
pub fn excluded(globs: &[Exclude], rel: &[u8], name: &[u8], dir: bool) -> bool {
    globs
        .iter()
        .rev()
        .find(|g| g.is_match(rel, name, dir))
        .is_some_and(|g| !g.negated)
}

fn class_end(t: &[u8], open: usize) -> Result<usize, String> {
    let n = t.len();
    let mut j = open + 1;
    if j < n && matches!(t[j], b'!' | b'^') {
        j += 1;
    }
    let mut first = true;
    while j < n {
        let c = t[j];
        if !first && c == b']' {
            return Ok(j + 1);
        }
        if c == b'['
            && t.get(j + 1) == Some(&b':')
            && let Some(k) = memchr::memmem::find(&t[j + 2..], b":]")
        {
            let close = j + 2 + k + 2;
            if close >= n {
                return Ok(n);
            }
            j = close;
            first = false;
            continue;
        }
        let esc = c == b'\\' && j + 1 < n;
        let lo = t[j + usize::from(esc)];
        j += 1 + usize::from(esc);
        first = false;
        if j + 1 < n && t[j] == b'-' && t[j + 1] != b']' {
            j += 1;
            let esc = t[j] == b'\\' && j + 1 < n;
            let hi = t[j + usize::from(esc)];
            j += 1 + usize::from(esc);
            if hi < lo {
                let show = |b: u8| String::from_utf8_lossy(&[b]).into_owned();
                return Err(format!("invalid range; '{}' > '{}'", show(lo), show(hi)));
            }
        }
    }
    Err("unclosed character class; missing ']'".into())
}

/// Refuses the malformed globs fd refuses.
pub fn check_syntax(text: &str) -> Result<(), String> {
    let t = text.as_bytes();
    let (mut depth, mut i) = (0u32, 0);
    while i < t.len() {
        match t[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' if depth == 0 => {
                return Err("unopened alternate group; missing '{' (escape it with '[}]')".into());
            }
            b'}' => depth -= 1,
            b'[' => {
                i = class_end(t, i)?;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    if depth > 0 {
        return Err("unclosed alternate group; missing '}' (escape it with '[{]')".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(p: &str, t: &str) -> bool {
        Matcher::new(p.as_bytes(), false).is_match(t.as_bytes())
    }

    #[test]
    fn stars_stay_inside_segments_and_globstars_span_them() {
        assert!(m("**/x", "x") && m("a/**/b", "a/b") && m("a/**/b", "a/c/d/b"));
        assert!(!m("*", "a/b") && m("a/*", "a/b") && !m("a/**", "a"));
        assert!(m("*a*a*b", "aaaab") && !m("*a*a*b", "aaaa"));
    }

    #[test]
    fn classes_follow_posix() {
        assert!(m("[[:alpha:]-]x", "-x") && m("[]a]", "]") && m("[!a]", "b"));
        assert!(!m("[z-a]", "b") && m("[ab", "[ab") && !m("[!a]", "/"));
    }

    #[test]
    fn braces_expand_and_drop_empty_alternatives() {
        assert!(m("{a,b{c,d}}", "bd") && m("x{,y}", "xy") && !m("x{,y}", "x"));
        assert_eq!(expand(b"{}").len(), 1);
    }

    #[test]
    fn arbitrary_patterns_never_panic() {
        let alphabet = b"ab*?[]!^-\\{},/:.";
        let mut seed = 1u64;
        for _ in 0..200_000 {
            let mut word = |max: u64| -> Vec<u8> {
                let mut step = || {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    seed
                };
                (0..step() % max)
                    .map(|_| alphabet[(step() % alphabet.len() as u64) as usize])
                    .collect()
            };
            let (p, t) = (word(9), word(7));
            Matcher::new(&p, true).is_match(&t);
            excluded(&[Exclude::new(&p)], &t, &t, true);
            let _ = check_syntax(std::str::from_utf8(&p).unwrap());
        }
    }
}
