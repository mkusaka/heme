//! Angle autolinks (CommonMark 6.5) and bare GFM autolinks.
use crate::bytes::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AutoKind {
    Uri,
    /// Needs `mailto:` in front.
    Email,
    /// An address with its own `mailto:` or `xmpp:` prefix.
    Address,
    /// Needs `http://` in front.
    Www,
}

/// An optional autolink in two registers: `st == usize::MAX` means none, and the kind sits in the
/// low two bits beside the end.
#[derive(Clone, Copy, Debug)]
pub struct Auto {
    pub st: usize,
    en_kind: usize,
}

impl Auto {
    pub const NONE: Auto = Auto {
        st: usize::MAX,
        en_kind: 0,
    };

    #[inline(always)]
    pub fn new(kind: AutoKind, st: usize, en: usize) -> Auto {
        Auto {
            st,
            en_kind: en << 2 | kind as usize,
        }
    }

    #[inline(always)]
    pub fn is_some(self) -> bool {
        self.st != usize::MAX
    }

    #[inline(always)]
    pub fn en(self) -> usize {
        self.en_kind >> 2
    }

    #[inline(always)]
    pub fn kind(self) -> AutoKind {
        match self.en_kind & 3 {
            0 => AutoKind::Uri,
            1 => AutoKind::Email,
            2 => AutoKind::Address,
            _ => AutoKind::Www,
        }
    }
}

fn angle_uri(s: &[u8]) -> bool {
    let k = s
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
        .count();
    s.len() >= 3
        && s[0].is_ascii_alphabetic()
        && (2..=32).contains(&k)
        && s.get(k) == Some(&b':')
        && !s[k + 1..].iter().any(|b| matches!(b, 1..=32 | 127 | b'<'))
}

fn angle_email(s: &[u8]) -> bool {
    let Some(at) = memchr::memchr(b'@', s) else {
        return false;
    };
    let local = |b: &u8| b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(b);
    let label = |l: &[u8]| {
        (1..=63).contains(&l.len())
            && l[0].is_ascii_alphanumeric()
            && l[l.len() - 1].is_ascii_alphanumeric()
            && l.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'-')
    };
    at > 0 && s[..at].iter().all(local) && s[at + 1..].split(|b| *b == b'.').all(label)
}

/// Kind of the autolink body between `<` and `>`.
pub fn angle_kind(s: &[u8]) -> Option<AutoKind> {
    if angle_uri(s) {
        Some(AutoKind::Uri)
    } else if angle_email(s) {
        Some(AutoKind::Email)
    } else {
        None
    }
}

/// Whether the text between `<` and `>` is a URI or email autolink.
pub fn is_angle_autolink(s: &[u8]) -> bool {
    !s.contains(&b'>') && angle_kind(s).is_some()
}

fn local_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-' | b'_')
}

fn email_domain_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn host_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b >= 128 || b == b'-' || b == b'_'
}

fn boundary(b: u8) -> bool {
    is_wide_space(b) || matches!(b, b'*' | b'_' | b'~' | b'(')
}

/// End of the host starting at `from`, and whether it is a valid domain: no underscore in its
/// last two segments, and a dot unless the URL has an explicit scheme.
fn domain(s: &[u8], from: usize, kind: AutoKind) -> (usize, bool) {
    let (mut i, mut segment) = (from, from);
    let mut dots = 0;
    let mut underscore = s.len();
    let mut previous = false;
    while i < s.len() {
        let b = s[i];
        if b == b'.' {
            if i == segment || !s.get(i + 1).is_some_and(|b| host_byte(*b)) {
                break;
            }
            previous = underscore < i;
            underscore = s.len();
            dots += 1;
            segment = i + 1;
        } else if !host_byte(b) {
            break;
        } else if b == b'_' && underscore == s.len() {
            underscore = i;
        }
        i += 1;
    }
    // A trailing emphasis marker is not part of the domain.
    while i > segment && s[i - 1] == b'_' {
        i -= 1;
    }
    let ok = i > segment && (dots != 0 || kind == AutoKind::Uri) && !previous && underscore >= i;
    (i, ok)
}

fn url_start(s: &[u8], from: usize, colon: usize) -> Option<usize> {
    if colon + 3 >= s.len() || s[colon + 1] != b'/' || s[colon + 2] != b'/' {
        return None;
    }
    let head = &s[from..colon];
    let scheme = [&b"https"[..], b"http", b"ftp"]
        .into_iter()
        .find(|p| head.len() >= p.len() && head[head.len() - p.len()..].eq_ignore_ascii_case(p))?;
    let st = colon - scheme.len();
    let ok = st == 0 || boundary(s[st - 1]) || matches!(s[st - 1], b'"' | b'\'');
    ok.then_some(st)
}

/// Whether `prefix` ends at `st` and is not the tail of a longer word.
fn has_prefix(s: &[u8], from: usize, st: usize, prefix: &[u8]) -> bool {
    s[from..st]
        .strip_suffix(prefix)
        .is_some_and(|rest| !rest.last().is_some_and(u8::is_ascii_alphanumeric))
}

fn email_at(s: &[u8], mail: usize, from: usize) -> Auto {
    let mut st = mail;
    while st > from && local_byte(s[st - 1]) {
        st -= 1;
    }
    let mut i = mail + 1;
    let mut segment = i;
    let mut dot = false;
    while i < s.len() {
        if s[i] == b'.' {
            if i == segment || !s.get(i + 1).is_some_and(|b| email_domain_byte(*b)) {
                break;
            }
            dot = true;
            segment = i + 1;
        } else if !email_domain_byte(s[i]) {
            break;
        }
        i += 1;
    }
    if st == mail || !dot || i == segment || !s[i - 1].is_ascii_alphanumeric() {
        return Auto::NONE;
    }
    if has_prefix(s, from, st, b"mailto:") {
        return Auto::new(AutoKind::Address, st - 7, i);
    }
    if has_prefix(s, from, st, b"xmpp:") {
        // One resource segment, which can itself look like an address.
        if s.get(i) == Some(&b'/') {
            i += 1;
            while let Some(b) = s.get(i) {
                let dotted = *b == b'.' && s.get(i + 1).is_some_and(u8::is_ascii_alphanumeric);
                if !b.is_ascii_alphanumeric() && *b != b'@' && !dotted {
                    break;
                }
                i += 1;
            }
        }
        return Auto::new(AutoKind::Address, st - 5, i);
    }
    Auto::new(AutoKind::Email, st, i)
}

/// Next bare URL or address at or after `from`, up to the end of its host only: it may turn out
/// to sit inside a code span or link, and scanning whole paths first would be quadratic.
#[inline]
pub fn bare_next(s: &[u8], from: usize) -> Auto {
    let probe = find_auto(s, from);
    if probe == s.len() {
        return Auto::NONE;
    }
    bare_next_from(s, from, probe)
}

/// `bare_next` when the first candidate at or after `from` is already known.
pub fn bare_next_from(s: &[u8], from: usize, probe: usize) -> Auto {
    let mut t = probe;
    let mut skip_www = from;
    while t < s.len() {
        let found = match s[t] {
            b'@' => {
                let hit = email_at(s, t, from);
                if hit.is_some() {
                    return hit;
                }
                None
            }
            b':' => url_start(s, from, t).map(|st| (st, t + 3, AutoKind::Uri)),
            _ if t >= skip_www && (t == 0 || boundary(s[t - 1])) && s[t..].starts_with(b"www.") => {
                Some((t, t + 4, AutoKind::Www))
            }
            _ => None,
        };
        if let Some((st, host, kind)) = found {
            let (en, ok) = domain(s, host, kind);
            if ok {
                return Auto::new(kind, st, en);
            }
            skip_www = en;
        }
        t = find_auto(s, t + 1);
    }
    Auto::NONE
}

/// Lower bound for the start of whatever the candidate at `probe` turns out to be, so that text
/// before it can be parsed without resolving the candidate.
#[inline]
pub fn min_start(s: &[u8], from: usize, probe: usize) -> usize {
    match s.get(probe) {
        None => s.len(),
        Some(b'w') => {
            let mut st = probe;
            while st > from && local_byte(s[st - 1]) {
                st -= 1;
            }
            if st > from && s[st - 1] == b':' {
                st = if st - from >= 7 { st - 7 } else { from };
            }
            st
        }
        Some(b':') if probe >= from + 6 => probe - 6,
        Some(_) => from,
    }
}

/// Extends a committed bare URL over its path, minus trailing punctuation, unmatched closing
/// parentheses and an entity-like suffix.
pub fn bare_finish(s: &[u8], head: Auto) -> Auto {
    if matches!(head.kind(), AutoKind::Email | AutoKind::Address) {
        return head;
    }
    let (mut open, mut close) = (0usize, 0usize);
    let head_en = head.en();
    let mut end = head_en;
    while let Some(b) = s.get(end).filter(|b| !is_wide_space(**b) && **b != b'<') {
        open += usize::from(*b == b'(');
        close += usize::from(*b == b')');
        end += 1;
    }
    while end > head_en {
        match s[end - 1] {
            b'?' | b'!' | b'.' | b',' | b':' | b'*' | b'_' | b'~' | b'"' | b'\'' => end -= 1,
            b')' if close > open => {
                close -= 1;
                end -= 1;
            }
            b';' => {
                let mut k = end - 1;
                while k > head_en && s[k - 1].is_ascii_alphanumeric() {
                    k -= 1;
                }
                if k == head_en || k == end - 1 || s[k - 1] != b'&' {
                    break;
                }
                end = k - 1;
            }
            _ => break,
        }
    }
    Auto::new(head.kind(), head.st, end)
}
