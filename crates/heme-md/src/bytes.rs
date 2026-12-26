//! Byte classes and the block-wise scans the parser and both renderers share.
use memchr::memchr;

/// First `needle` in `s[from..to]`, or `to`.
pub fn find(s: &[u8], from: usize, to: usize, needle: u8) -> usize {
    memchr(needle, &s[from..to]).map_or(to, |k| from + k)
}

pub fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// Space, tab, LF, FF and CR.
pub fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 12 | b'\r')
}

/// `is_space` plus vertical tab (cmark's `cmark_isspace`).
pub fn is_wide_space(b: u8) -> bool {
    matches!(b, b' ' | 9..=13)
}

pub fn after_blanks(s: &[u8], from: usize) -> usize {
    let n = s[from..].iter().take_while(|b| is_blank(**b)).count();
    from + n
}

pub fn all_blank(s: &[u8]) -> bool {
    s.iter().all(|b| is_blank(*b))
}

pub fn run_len(s: &[u8], from: usize, ch: u8) -> usize {
    s[from..].iter().take_while(|b| **b == ch).count()
}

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
pub fn escaped_at(s: &[u8], i: usize) -> bool {
    s[..i].iter().rev().take_while(|b| **b == b'\\').count() % 2 == 1
}

/// First position in `s[from..to]` whose byte satisfies `hit`, or `to`. Fixed-size blocks are
/// tested without branches so that the compiler can vectorize them on every target.
#[inline(always)]
fn scan(s: &[u8], from: usize, to: usize, hit: impl Fn(u8) -> bool) -> usize {
    const BLOCK: usize = 32;
    let s = &s[..to];
    let mut i = from;
    // Most runs end within a few bytes, before a block test pays for itself.
    let head = (from + 8).min(to);
    while i < head {
        if hit(s[i]) {
            return i;
        }
        i += 1;
    }
    while let Some(block) = s.get(i..).and_then(|r| r.first_chunk::<BLOCK>()) {
        let mut mask = [0u8; BLOCK];
        for (m, b) in mask.iter_mut().zip(block) {
            *m = hit(*b) as u8;
        }
        if mask.iter().fold(0, |a, m| a | m) != 0 {
            return i + mask.iter().position(|m| *m != 0).unwrap_or(0);
        }
        i += BLOCK;
    }
    while i < to {
        if hit(s[i]) {
            return i;
        }
        i += 1;
    }
    to
}

#[inline(always)]
const fn inline_special(b: u8) -> bool {
    // [ \ ] _ ` without ^
    ((b.wrapping_sub(b'[') <= 5) & (b != b'^'))
        | (b == b'\n')
        | (b == b'!')
        | (b == b'&')
        | (b == b'*')
        | (b == b'<')
        | (b == b'~')
}

#[inline(always)]
const fn xhtml_escape(b: u8) -> bool {
    (b == 0) | (b == b'"') | (b == b'&') | (b == b'<') | (b == b'>')
}

/// What a byte rules out for short text, so that one lookup per byte replaces several scans.
const NOT_HTML: u8 = 1;
const NOT_XHTML: u8 = 2;
const NOT_GFM: u8 = 4;
const NOT_ANSI: u8 = 8;

static RULED_OUT: [u8; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let b = i as u8;
        if inline_special(b) {
            t[i] = NOT_HTML | NOT_XHTML | NOT_ANSI;
        }
        if xhtml_escape(b) {
            t[i] |= NOT_HTML | NOT_XHTML;
        }
        if b == b'\'' {
            t[i] |= NOT_HTML;
        }
        if matches!(b, b'@' | b':' | b'w') {
            t[i] |= NOT_GFM;
        }
        if b < 32 || b >= 127 {
            t[i] |= NOT_ANSI;
        }
        i += 1;
    }
    t
};

fn is_plain(s: &[u8], mask: u8) -> bool {
    s.len() <= 48 && s.iter().fold(0, |a, b| a | RULED_OUT[usize::from(*b)]) & mask == 0
}

/// Whether short text is written to HTML unchanged: no inline syntax and nothing to escape.
pub fn is_plain_html(s: &[u8], xhtml: bool, gfm: bool) -> bool {
    let auto = if gfm { NOT_GFM } else { 0 };
    is_plain(s, auto | if xhtml { NOT_XHTML } else { NOT_HTML })
}

/// Whether short text is printable ASCII without inline syntax, one column per byte.
pub fn is_plain_ansi(s: &[u8], gfm: bool) -> bool {
    is_plain(s, NOT_ANSI | if gfm { NOT_GFM } else { 0 })
}

/// First byte that can start Markdown inline syntax.
pub fn find_special(s: &[u8], from: usize, to: usize) -> usize {
    scan(s, from, to, inline_special)
}

/// First byte HTML text must escape; an apostrophe counts only in the document flavor.
pub fn find_escape(s: &[u8], from: usize, xhtml: bool) -> usize {
    if xhtml {
        scan(s, from, s.len(), xhtml_escape)
    } else {
        scan(s, from, s.len(), |b| xhtml_escape(b) | (b == b'\''))
    }
}

/// Like `find_escape`, also stopping at a line feed.
pub fn find_escape_or_lf(s: &[u8], from: usize, xhtml: bool) -> usize {
    if xhtml {
        scan(s, from, s.len(), |b| xhtml_escape(b) | (b == b'\n'))
    } else {
        scan(s, from, s.len(), |b| {
            xhtml_escape(b) | (b == b'\'') | (b == b'\n')
        })
    }
}

/// First byte outside printable ASCII starting at `low`.
pub fn ascii_end(s: &[u8], from: usize, low: u8) -> usize {
    scan(s, from, s.len(), |b| (b < low) | (b >= 127))
}

/// First byte that may need removal from terminal output: C0 except tab, DEL, or the lead byte
/// of a C1, bidi or line-separator scalar.
pub fn find_unclean(s: &[u8], from: usize) -> usize {
    scan(s, from, s.len(), |b| {
        ((b < 32) & (b != b'\t')) | (b == 127) | (b == 0xc2) | (b == 0xd8) | (b == 0xe2)
    })
}

/// First candidate for a bare GFM autolink: `@`, `ww` or `://`.
pub fn find_auto(s: &[u8], from: usize) -> usize {
    #[inline(always)]
    fn hit(b: u8, next: u8) -> bool {
        (b == b'@') | ((b == b'w') & (next == b'w')) | ((b == b':') & (next == b'/'))
    }
    const BLOCK: usize = 32;
    let mut i = from;
    loop {
        while let Some(pair) = s.get(i..).and_then(|r| r.first_chunk::<{ BLOCK + 1 }>()) {
            let mut any = 0;
            for j in 0..BLOCK {
                any |= hit(pair[j], pair[j + 1]) as u8;
            }
            if any != 0 {
                break;
            }
            i += BLOCK;
        }
        while i < s.len() && !hit(s[i], s.get(i + 1).copied().unwrap_or(0)) {
            i += 1;
        }
        if i < s.len() && s[i] == b':' && s.get(i + 2) != Some(&b'/') {
            i += 1;
            continue;
        }
        return i;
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
            for at in 0..80 {
                let s = "a".repeat(at) + text + &"b".repeat(at % 7);
                let want = if ok { at } else { s.len() };
                assert_eq!(find_auto(s.as_bytes(), 0), want, "{s}");
            }
        }
    }

    #[test]
    fn block_scans_agree_with_a_byte_loop() {
        for b in 0..=255u8 {
            assert_eq!(inline_special(b), b"\\`*_~[]!<&\n".contains(&b), "{b}");
        }
        for len in 0..100 {
            for at in 0..=len {
                let mut s = vec![b'a'; len];
                if at < len {
                    s[at] = b'&';
                }
                assert_eq!(find_special(&s, 0, len), at);
                assert_eq!(find_escape(&s, at / 2, true), at);
            }
        }
    }
}
