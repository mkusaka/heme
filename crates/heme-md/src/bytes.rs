//! Byte classes and the vector scans of pkg/md/md.blood that the parser and renderers share.
use crate::simd::{ByteSet, V16, V32, find_first, load16, load32, mask64, tz};
use memchr::memchr;

/// First `needle` in `s[from..to]`, or `to`.
#[inline]
pub fn find(s: &[u8], from: usize, to: usize, needle: u8) -> usize {
    memchr(needle, &s[from..to]).map_or(to, |k| from + k)
}

#[inline(always)]
pub fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// Space, tab, LF, FF and CR.
#[inline(always)]
pub fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 12 | b'\r')
}

/// `is_space` plus vertical tab (cmark's `cmark_isspace`).
#[inline(always)]
pub fn is_wide_space(b: u8) -> bool {
    matches!(b, b' ' | 9..=13)
}

#[inline]
pub fn after_blanks(s: &[u8], from: usize) -> usize {
    let mut i = from;
    while i < s.len() && is_blank(s[i]) {
        i += 1;
    }
    i
}

#[inline]
pub fn all_blank(s: &[u8]) -> bool {
    s.iter().all(|b| is_blank(*b))
}

#[inline(always)]
pub fn run_len(s: &[u8], from: usize, ch: u8) -> usize {
    let mut i = from;
    while i < s.len() && s[i] == ch {
        i += 1;
    }
    i - from
}

#[inline]
pub fn trim_blanks(s: &[u8], mut st: usize, mut en: usize) -> (usize, usize) {
    while st < en && is_blank(s[st]) {
        st += 1;
    }
    while en > st && is_blank(s[en - 1]) {
        en -= 1;
    }
    (st, en)
}

/// Whether an odd run of backslashes precedes `i`.
#[inline(always)]
pub fn escaped_at(s: &[u8], i: usize) -> bool {
    let mut k = i;
    while k > 0 && s[k - 1] == b'\\' {
        k -= 1;
    }
    (i - k) % 2 == 1
}

/// The bytes that can start Markdown inline syntax.
pub struct Special;
impl ByteSet for Special {
    const SET: &'static [u8] = b"\\`*_~[]!<&\n";
}

/// What HTML text must escape. The CommonMark and GFM serializers leave an apostrophe alone.
struct Xhtml;
impl ByteSet for Xhtml {
    const SET: &'static [u8] = b"\0&<>\"";
}
struct Html;
impl ByteSet for Html {
    const SET: &'static [u8] = b"\0&<>\"'";
}
struct XhtmlLf;
impl ByteSet for XhtmlLf {
    const SET: &'static [u8] = b"\0&<>\"\n";
}
struct HtmlLf;
impl ByteSet for HtmlLf {
    const SET: &'static [u8] = b"\0&<>\"'\n";
}

/// Inline syntax except the line feed, together with the bytes to escape.
struct NotPlainXhtml;
impl ByteSet for NotPlainXhtml {
    const SET: &'static [u8] = b"\\`*_~[]!<&\0>\"";
}
struct NotPlainHtml;
impl ByteSet for NotPlainHtml {
    const SET: &'static [u8] = b"\\`*_~[]!<&\0>\"'";
}
/// `NotPlainXhtml` plus the bytes that trigger bare autolinks. `ww` is tested separately.
struct NotPlainGfm;
impl ByteSet for NotPlainGfm {
    const SET: &'static [u8] = b"\\`*_~[]!<&\0>\":@";
}

#[inline(always)]
fn has<S: ByteSet>(b: u8) -> bool {
    S::LUT[usize::from(b)]
}

/// First byte that can start inline syntax in `s[from..to]`, or `to`.
#[inline]
pub fn find_special(s: &[u8], from: usize, to: usize) -> usize {
    find_first(&s[..to], from, Special::test, has::<Special>)
}

/// `find_special` that keeps the last vector mask, so that the next hits in the same 64 bytes
/// need no new load.
#[derive(Default)]
pub struct SpecialCursor {
    base: usize,
    mask: u64,
}

impl SpecialCursor {
    #[inline]
    pub fn next(&mut self, s: &[u8], from: usize, to: usize) -> usize {
        if from >= to {
            return to;
        }
        let mut i = from;
        let gone = i.wrapping_sub(self.base);
        if self.mask != 0 && gone < 64 {
            let rest = self.mask >> gone;
            if rest != 0 {
                return (i + rest.trailing_zeros() as usize).min(to);
            }
            self.mask = 0;
            i = self.base.wrapping_add(64);
            if i >= to {
                return to;
            }
        }
        if has::<Special>(s[i]) {
            return i;
        }
        self.refill(&s[..to], i + 1)
    }

    fn refill(&mut self, s: &[u8], from: usize) -> usize {
        let mut at = from;
        while at + 64 <= s.len() {
            let a = load32(s, at).map(Special::test);
            let b = load32(s, at + 32).map(Special::test);
            if a.or(b).any() {
                self.base = at;
                self.mask = mask64([a.0, a.1, b.0, b.1]);
                return at + self.mask.trailing_zeros() as usize;
            }
            at += 64;
        }
        if at + 32 <= s.len() {
            let v = load32(s, at).map(Special::test);
            if v.any() {
                // Place the 32 lanes in the upper half of a window that ends with them.
                let m = v.mask();
                self.base = at.wrapping_sub(32);
                self.mask = u64::from(m) << 32;
                return at + tz(m);
            }
            at += 32;
        }
        find_first(s, at, Special::test, has::<Special>)
    }
}

/// First byte HTML text must escape; an apostrophe counts only in the document flavor.
#[inline]
pub fn find_escape(s: &[u8], from: usize, xhtml: bool) -> usize {
    if xhtml {
        find_first(s, from, Xhtml::test, has::<Xhtml>)
    } else {
        find_first(s, from, Html::test, has::<Html>)
    }
}

/// Like `find_escape`, also stopping at a line feed.
pub fn find_escape_or_lf(s: &[u8], from: usize, xhtml: bool) -> usize {
    if xhtml {
        find_first(s, from, XhtmlLf::test, has::<XhtmlLf>)
    } else {
        find_first(s, from, HtmlLf::test, has::<HtmlLf>)
    }
}

#[inline(always)]
pub fn escape_lanes(v: V32, xhtml: bool) -> V32 {
    if xhtml {
        v.map(Xhtml::test)
    } else {
        v.map(Html::test)
    }
}

#[inline(always)]
pub fn is_escape(b: u8, xhtml: bool) -> bool {
    if xhtml {
        has::<Xhtml>(b)
    } else {
        has::<Html>(b)
    }
}

#[inline(always)]
fn none_of<S: ByteSet>(s: &[u8]) -> bool {
    let n = s.len();
    let mut at = 0;
    while n - at >= 64 {
        let v = load32(s, at)
            .map(S::test)
            .or(load32(s, at + 32).map(S::test));
        if v.any() {
            return false;
        }
        at += 64;
    }
    if n - at >= 32 {
        if load32(s, at).map(S::test).any() {
            return false;
        }
        at += 32;
    }
    s[at..].iter().all(|b| !has::<S>(*b))
}

/// Whether a paragraph is written to HTML unchanged: no inline syntax other than line feeds and
/// nothing to escape. Callers check for blanks before a line feed.
pub fn is_plain_para(s: &[u8], xhtml: bool) -> bool {
    if xhtml {
        none_of::<NotPlainXhtml>(s)
    } else {
        none_of::<NotPlainHtml>(s)
    }
}

/// `is_plain_para` for GFM, which also rules out `:`, `@` and `ww`.
pub fn is_plain_para_gfm(s: &[u8]) -> bool {
    let n = s.len();
    let w = V16::splat(b'w');
    let mut at = 0;
    while n - at > 32 {
        let here = load32(s, at);
        let next = load32(s, at + 1);
        let ww = V32(
            here.0.eq(w).and(next.0.eq(w)),
            here.1.eq(w).and(next.1.eq(w)),
        );
        if here.map(NotPlainGfm::test).or(ww).any() {
            return false;
        }
        at += 32;
    }
    let mut prev = 0;
    for b in &s[at..] {
        if has::<NotPlainGfm>(*b) || (*b == b'w' && prev == b'w') {
            return false;
        }
        prev = *b;
    }
    true
}

/// Whether a one-line cell has no inline syntax and nothing to escape. For short text only.
#[inline(always)]
pub fn is_plain_cell(s: &[u8], xhtml: bool) -> bool {
    s.iter().all(|b| is_plain_cell_byte(*b, xhtml))
}

#[inline(always)]
pub fn is_plain_cell_byte(b: u8, xhtml: bool) -> bool {
    let plain = if xhtml {
        !has::<NotPlainXhtml>(b)
    } else {
        !has::<NotPlainHtml>(b)
    };
    plain && b != b'\n'
}

/// Lanes that keep a table row from being copied through (line feeds are never in a row).
#[inline(always)]
pub fn not_plain_lanes(v: V32, xhtml: bool) -> V32 {
    if xhtml {
        v.map(NotPlainXhtml::test)
    } else {
        v.map(NotPlainHtml::test)
    }
}

/// Whether code text can be copied through: no line feed and nothing to escape. For short text.
#[inline(always)]
pub fn is_plain_code(s: &[u8], xhtml: bool) -> bool {
    s.iter()
        .all(|b| *b != b'\n' && *b != b'`' && !is_escape(*b, xhtml))
}

/// First byte outside printable ASCII starting at `low`.
#[inline]
pub fn ascii_end(s: &[u8], from: usize, low: u8) -> usize {
    let lanes = |v: V16| not_ascii(v, low);
    find_first(s, from, lanes, |b| b < low || b >= 127)
}

/// Lanes below `low` or from DEL up.
#[inline(always)]
pub fn not_ascii(v: V16, low: u8) -> V16 {
    // Shifting the range to zero needs a single unsigned comparison.
    V16::splat(127 - low).le(v.sub(V16::splat(low)))
}

/// First byte that may need removal from terminal output: C0 except tab (and, if allowed, line
/// feeds), DEL, or the lead byte of a C1, bidi or line-separator scalar.
pub fn find_unclean(s: &[u8], from: usize, allow_lf: bool) -> usize {
    let skip = if allow_lf { b'\n' } else { b'\t' };
    let lanes = |v: V16| {
        let eq = |b| v.eq(V16::splat(b));
        let c0 = v.le(V16::splat(31));
        // `x & !y` as `x ^ (x & y)`.
        let kept = c0.and(eq(b'\t').or(eq(skip)));
        c0.xor(kept)
            .or(eq(127).or(eq(0xc2)))
            .or(eq(0xd8).or(eq(0xe2)))
    };
    find_first(s, from, lanes, |b| {
        (b < 32 && b != b'\t' && b != skip) || matches!(b, 127 | 0xc2 | 0xd8 | 0xe2)
    })
}

/// Whether every byte is printable ASCII without inline syntax (or, in GFM, autolink triggers).
/// With `allow_lf`, line feeds pass too; `check_lf` then rejects one after a blank.
pub fn is_plain_ascii(s: &[u8], gfm: bool, allow_lf: bool, check_lf: bool) -> bool {
    let n = s.len();
    let (lf, w) = (V16::splat(b'\n'), V16::splat(b'w'));
    let mut at = 0;
    while n - at > 32 {
        let v = load32(s, at);
        let set = if gfm {
            v.map(NotPlainGfm::test)
        } else {
            v.map(Special::test)
        };
        let is_lf = v.map(|v| v.eq(lf));
        let mut bad = set.or(v.map(|v| not_ascii(v, 32)));
        if allow_lf {
            // A line feed is outside the ASCII range, so `bad` holds all of `is_lf`.
            bad = V32(bad.0.sat_sub(is_lf.0), bad.1.sat_sub(is_lf.1));
        }
        if gfm {
            let next = load32(s, at + 1);
            bad = bad.or(V32(
                v.0.eq(w).and(next.0.eq(w)),
                v.1.eq(w).and(next.1.eq(w)),
            ));
        }
        if bad.any() {
            return false;
        }
        if check_lf {
            let mut m = is_lf.mask();
            while m != 0 {
                let k = at + tz(m);
                m &= m - 1;
                if k > 0 && is_wide_space(s[k - 1]) {
                    return false;
                }
            }
        }
        at += 32;
    }
    while at < n {
        let b = s[at];
        if b == b'\n' {
            if !allow_lf || (check_lf && at > 0 && is_wide_space(s[at - 1])) {
                return false;
            }
        } else if !(32..127).contains(&b)
            || has::<Special>(b)
            || (gfm && (matches!(b, b':' | b'@') || (b == b'w' && s.get(at + 1) == Some(&b'w'))))
        {
            return false;
        }
        at += 1;
    }
    true
}

/// First candidate for a bare GFM autolink: `@`, `ww` or `://`.
pub fn find_auto(s: &[u8], from: usize) -> usize {
    let n = s.len();
    let [at_sign, w, colon, slash] = (*b"@w:/").map(V16::splat);
    let lanes = |i: usize| {
        let (v, next) = (load16(s, i), load16(s, i + 1));
        v.eq(at_sign)
            .or(v.eq(w).and(next.eq(w)))
            .or(v.eq(colon).and(next.eq(slash)))
    };
    let mut i = from;
    'scan: loop {
        while n - i.min(n) > 64 {
            let v = [lanes(i), lanes(i + 16), lanes(i + 32), lanes(i + 48)];
            if v[0].or(v[1]).or(v[2].or(v[3])).any() {
                i += mask64(v).trailing_zeros() as usize;
                if s[i] == b':' && s.get(i + 2) != Some(&b'/') {
                    i += 1;
                    continue 'scan;
                }
                return i;
            }
            i += 64;
        }
        while n - i.min(n) > 16 {
            let m = lanes(i).mask();
            if m != 0 {
                i += tz(m);
                if s[i] == b':' && s.get(i + 2) != Some(&b'/') {
                    i += 1;
                    continue 'scan;
                }
                return i;
            }
            i += 16;
        }
        while i < n {
            let next = s.get(i + 1);
            match s[i] {
                b'@' => return i,
                b'w' if next == Some(&b'w') => return i,
                b':' if next == Some(&b'/') && s.get(i + 2) == Some(&b'/') => return i,
                _ => i += 1,
            }
        }
        return n;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autolink_candidates_at_every_offset() {
        for (text, ok) in [
            ("@", true),
            ("ww", true),
            ("://", true),
            (":/x", false),
            ("w.", false),
        ] {
            for at in 0..200 {
                let s = "a".repeat(at) + text + &"b".repeat(at % 7);
                let want = if ok { at } else { s.len() };
                assert_eq!(find_auto(s.as_bytes(), 0), want, "{s}");
            }
        }
    }

    #[test]
    fn cursor_visits_every_special_byte() {
        for len in 0..200 {
            let mut s = vec![b'a'; len];
            for i in (0..len).step_by(1 + len % 37) {
                s[i] = b"*[\n&"[i % 4];
            }
            for to in [len, len / 2, len.saturating_sub(5)] {
                let want: Vec<usize> = (0..to).filter(|i| has::<Special>(s[*i])).collect();
                let (mut c, mut i, mut got) = (SpecialCursor::default(), 0, vec![]);
                loop {
                    i = c.next(&s, i, to);
                    if i >= to {
                        break;
                    }
                    got.push(i);
                    i += 1;
                }
                assert_eq!(got, want);
            }
        }
    }

    #[test]
    fn plain_tests_agree_with_a_byte_loop() {
        for len in [0, 1, 31, 32, 33, 64, 65, 97] {
            for at in 0..len {
                for b in 0..=255u8 {
                    let mut s = vec![b'a'; len];
                    s[at] = b;
                    let special = Special::SET.contains(&b);
                    let escape = Xhtml::SET.contains(&b);
                    let lf = b == b'\n';
                    assert_eq!(is_plain_para(&s, true), lf || !(special || escape));
                    assert_eq!(
                        is_plain_para(&s, false),
                        lf || !(special || escape || b == b'\'')
                    );
                    let auto = b == b':' || b == b'@';
                    assert_eq!(is_plain_para_gfm(&s), lf || !(special || escape || auto));
                    let ascii = (32..127).contains(&b) && !special;
                    assert_eq!(is_plain_ascii(&s, false, false, false), ascii);
                    assert_eq!(is_plain_ascii(&s, false, true, true), ascii || lf);
                    assert_eq!(
                        find_unclean(&s, 0, false) == len,
                        !matches!(b, 0..=8 | 10..=31 | 127 | 0xc2 | 0xd8 | 0xe2)
                    );
                }
                let mut s = vec![b'a'; len];
                s[at] = b'w';
                assert!(is_plain_para_gfm(&s) && is_plain_ascii(&s, true, true, true));
                if at > 0 {
                    s[at - 1] = b'w';
                    assert!(!is_plain_para_gfm(&s) && !is_plain_ascii(&s, true, true, true));
                    s[at - 1] = b' ';
                    s[at] = b'\n';
                    assert!(is_plain_ascii(&s, true, true, false));
                    assert!(!is_plain_ascii(&s, true, true, true));
                }
            }
        }
    }
}
