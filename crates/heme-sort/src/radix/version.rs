//! `-V` words: eight-byte windows of GNU `filevercmp`'s first pass.

/// 5 for `~`, the letter itself, 0 for digits, and at least 128 for the rest.
const CODES: [u8; 256] = {
    let mut codes = [255; 256];
    let mut c = 0;
    while c < 127 {
        let b = c as u8;
        codes[c] = match b {
            b'0'..=b'9' => 0,
            b'~' => 5,
            _ if b.is_ascii_alphabetic() => b,
            _ => 128 + b,
        };
        c += 1;
    }
    codes
};

/// The end of a name acts like endless runs of empty numbers.
const END: u64 = 6;
const ENDS: u64 = 0x0606_0606_0606_0606;
/// Longer digit runs share one length code and end the word.
const LONGEST: usize = 58;

/// `~` and letters.
fn is_word(c: Option<&u8>) -> bool {
    c.is_some_and(|c| (1..128).contains(&CODES[usize::from(*c)]))
}

/// The word at `skip`, and whether the name continues after it. A digit run
/// gives its significant length and its digits in pairs. The suffix is left
/// out: only the exact comparator may order names by it.
#[inline(always)]
pub fn version_word(s: &[u8], skip: usize) -> (u64, bool) {
    match s {
        [] => (0, false),
        b"." => (1 << 56, false),
        b".." => (2 << 56, false),
        [b'.', ..] => window(
            s,
            skip,
            if skip == 0 { 3 } else { 0 },
            Anchor { at: 1, pos: 1 },
        ),
        _ => window(s, skip, 0, Anchor::default()),
    }
}

/// `version_word` that resumes at a place found by `anchor` in a name with the
/// same start.
pub fn version_word_from(s: &[u8], skip: usize, from: Anchor) -> (u64, bool) {
    if from.at == 0 || from.at > s.len() || from.pos > skip {
        return version_word(s, skip);
    }
    window(s, skip, 0, from)
}

/// The two digits `s[j..end]` starts with, or its last one, as one code.
#[inline(always)]
fn pair(s: &[u8], j: usize, end: usize) -> u64 {
    let first = u64::from(s[j] - b'0');
    if j + 1 < end {
        first * 10 + u64::from(s[j + 1] - b'0')
    } else {
        first
    }
}

/// Packs codes `skip..skip + 8`, given that code `from.pos` is that of
/// `s[from.at]`.
#[inline(always)]
fn window(s: &[u8], skip: usize, mut word: u64, from: Anchor) -> (u64, bool) {
    let Some(stop) = skip.checked_add(8) else {
        return (ENDS, false);
    };
    let (mut i, mut pos, mut n, mut checked) = (from.at, from.pos, s.len(), from.at);
    let (mut saturated, mut split) = (false, false);
    // Codes below `skip` are only counted.
    while pos < skip && i < n {
        let c = s[i];
        match CODES[usize::from(c)] {
            1..128 => {
                pos += 1;
                i += 1;
            }
            0 => {
                let first;
                (first, i) = number(s, i, n);
                let pairs = (i - first).div_ceil(2);
                pos += 1;
                if i - first >= LONGEST {
                    saturated = true;
                    break;
                }
                if pairs <= skip - pos {
                    pos += pairs;
                } else {
                    let mut j = first + (skip - pos) * 2;
                    pos = skip;
                    while j < i && pos < stop {
                        word = word << 8 | pair(s, j, i);
                        j += 2;
                        pos += 1;
                    }
                    i = i.min(j);
                }
            }
            code => {
                if c == b'.' && i >= checked && is_word(s.get(i + 1)) {
                    checked = after_suffixes(s, i);
                    if checked == s.len() {
                        n = i;
                        break;
                    }
                }
                pos += 1;
                if code == 255 {
                    if pos == skip {
                        word = u64::from(c);
                    }
                    pos += 1;
                }
                i += 1;
            }
        }
    }
    while !saturated && pos < stop && i < n {
        let c = s[i];
        match CODES[usize::from(c)] {
            code @ 1..128 => {
                word = word << 8 | u64::from(code);
                pos += 1;
                i += 1;
            }
            0 => {
                let first;
                (first, i) = number(s, i, n);
                let len = i - first;
                word = word << 8 | (END + len.min(LONGEST) as u64);
                pos += 1;
                saturated = len >= LONGEST;
                let mut j = first;
                while !saturated && j < i && pos < stop {
                    word = word << 8 | pair(s, j, i);
                    j += 2;
                    pos += 1;
                }
                if !saturated {
                    i = i.min(j);
                }
            }
            code => {
                if c == b'.' && i >= checked && is_word(s.get(i + 1)) {
                    checked = after_suffixes(s, i);
                    if checked == s.len() {
                        n = i;
                        break;
                    }
                }
                word = word << 8 | u64::from(code);
                pos += 1;
                // Bytes above 126 share a code and are told apart after it.
                if code == 255 {
                    if pos < stop {
                        word = word << 8 | u64::from(c);
                        pos += 1;
                    } else {
                        split = true;
                    }
                }
                i += 1;
            }
        }
    }
    let more = !saturated && i < n || split;
    let rest = 8 * (stop - pos.max(skip)) as u32;
    let word = match rest {
        0 => word,
        64 => ENDS,
        _ => word << rest | ENDS >> (64 - rest),
    };
    (word, more)
}

/// Start of the significant digits and end of the digit run at `i`.
#[inline(always)]
fn number(s: &[u8], mut i: usize, n: usize) -> (usize, usize) {
    while i < n && s[i] == b'0' {
        i += 1;
    }
    let first = i;
    while i < n && s[i].is_ascii_digit() {
        i += 1;
    }
    (first, i)
}

/// The end of the run `(\.[A-Za-z~][A-Za-z0-9~]*)*` at `at`.
fn after_suffixes(s: &[u8], mut at: usize) -> usize {
    while s.get(at) == Some(&b'.') && is_word(s.get(at + 1)) {
        at += 2;
        while s.get(at).is_some_and(|c| CODES[usize::from(*c)] < 128) {
            at += 1;
        }
    }
    at
}

/// A place in a name where packing may resume: byte `at` has code number `pos`.
/// Zero means the start.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Anchor {
    pub at: usize,
    pub pos: usize,
}

/// The last place in `s` before code `skip` that any name with the same bytes
/// before it shares. After a `.`, the next byte must not start a suffix; after a
/// digit, it must not be a digit.
pub fn anchor(s: &[u8], skip: usize) -> Anchor {
    let mut best = Anchor::default();
    if s.len() < 2 || skip == 0 || s[0] == b'.' {
        return best;
    }
    let (mut i, mut pos, mut checked) = (0, 0, 0);
    while pos < skip && i < s.len() {
        let c = s[i];
        let code = CODES[usize::from(c)];
        if code == 0 {
            let first;
            (first, i) = number(s, i, s.len());
            if i - first >= LONGEST {
                break;
            }
            pos += 1 + (i - first).div_ceil(2);
            if pos <= skip && i > checked && i < s.len() {
                best = Anchor { at: i, pos };
            }
            continue;
        }
        if c == b'.' && i >= checked && is_word(s.get(i + 1)) {
            checked = after_suffixes(s, i);
            if checked == s.len() {
                break;
            }
        }
        pos += 1 + usize::from(code == 255);
        i += 1;
        if pos <= skip && i > checked && code != 255 {
            best = Anchor { at: i, pos };
        }
    }
    best
}

/// Packs names that mostly start like the first one, whose start is then
/// scanned only once.
pub struct Resumer<'a> {
    start: &'a [u8],
    from: Anchor,
}

impl<'a> Resumer<'a> {
    pub fn new(first: &'a [u8], skip: usize) -> Resumer<'a> {
        let from = anchor(first, skip);
        let start = &first[..from.at];
        Resumer { start, from }
    }

    #[inline(always)]
    pub fn word(&self, s: &[u8], skip: usize) -> (u64, bool) {
        let shared = match self.start.last() {
            None => false,
            Some(last) => {
                same_start(s, self.start)
                    && s.get(self.start.len()).is_none_or(|next| match last {
                        b'.' => !is_word(Some(next)),
                        b'0'..=b'9' => !next.is_ascii_digit(),
                        _ => true,
                    })
            }
        };
        if shared {
            version_word_from(s, skip, self.from)
        } else {
            version_word(s, skip)
        }
    }
}

/// `s.starts_with(start)` without a call for up to 16 bytes.
#[inline(always)]
pub fn same_start(s: &[u8], start: &[u8]) -> bool {
    let n = start.len();
    if s.len() < n {
        return false;
    }
    let same = |a: &[u8], b: &[u8]| a.first_chunk::<8>() == b.first_chunk::<8>();
    if (8..=16).contains(&n) {
        same(s, start) && same(&s[n - 8..], &start[n - 8..])
    } else {
        s[..n] == *start
    }
}
