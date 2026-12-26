//! Grapheme clusters, their width in columns, and cuts that respect both.
use crate::tables::{BLOCKS, RECORDS};

/// How a terminal counts the columns of a cluster.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WidthMethod {
    /// The sum over its characters.
    Wcwidth,
    /// One width for the cluster.
    #[default]
    Unicode,
    /// Joined emoji are drawn separately.
    NoZwj,
    /// Like `Unicode`, but clusters with several visible characters take two columns.
    UnicodeWide,
}

/// `class << 2 | width` of a character.
fn record(c: u32) -> u8 {
    let i = c as usize;
    let entry = |i: usize| RECORDS[BLOCKS[i >> 6] as usize + (i & 63)];
    if i < 0x20000 {
        entry(i)
    } else if (0xE0000..0xE1000).contains(&i) {
        entry(i - 0xC0000)
    } else if i < 0x40000 && (i & 0xFFFF) < 0xFFFE {
        2
    } else {
        1
    }
}

/// Columns of one character by the Unicode tables.
pub fn char_width(c: char) -> usize {
    match c as u32 {
        0x20..0x7F => 1,
        0..0x80 => 0,
        c => (record(c) & 3) as usize,
    }
}

/// `char_width`, except that a lone jamo or regional indicator takes one column.
pub fn scalar_width(c: char) -> usize {
    match c as u32 {
        0x1160 | 0x1F1E6..=0x1F1FF => 1,
        _ => char_width(c),
    }
}

// Grapheme classes in `record`, as Blood numbers them.
const CR: u8 = 1;
const LF: u8 = 2;
const CONTROL: u8 = 3;
const EXTEND: u8 = 4;
const EXTEND_LINKING: u8 = 5;
const LINKER: u8 = 6;
const ZWJ: u8 = 7;
const REGIONAL: u8 = 8;
const PREPEND: u8 = 9;
const SPACING: u8 = 10;
const PICTOGRAPH: u8 = 16;
const CONSONANT: u8 = 17;
const LINKING_SPACING: u8 = 18;

/// What the characters so far allow to follow within the same cluster.
struct Joiner {
    class: u8,
    linked: bool,
    pict: bool,
    emoji: bool,
    regional: bool,
}

impl Joiner {
    fn new(first: u8) -> Joiner {
        Joiner {
            class: first,
            linked: matches!(first, LINKER | LINKING_SPACING),
            pict: first == PICTOGRAPH,
            emoji: false,
            regional: first == REGIONAL,
        }
    }

    fn joins(&self, b: u8) -> bool {
        let a = self.class;
        if a == CR && b == LF {
            return true;
        }
        if (CR..=CONTROL).contains(&a) || (CR..=CONTROL).contains(&b) {
            return false;
        }
        let hangul = match a {
            11 => matches!(b, 11 | 12 | 14 | 15),
            12 | 14 => matches!(b, 12 | 13),
            13 | 15 => b == 13,
            _ => false,
        };
        hangul
            || (EXTEND..=ZWJ).contains(&b)
            || b == SPACING
            || a == PREPEND
            || b == CONSONANT && self.linked
            || b == PICTOGRAPH && self.emoji
            || a == REGIONAL && b == REGIONAL && self.regional
    }

    fn advance(&mut self, b: u8) {
        *self = Joiner {
            class: b,
            linked: matches!(b, LINKER | LINKING_SPACING)
                || self.linked && matches!(b, EXTEND_LINKING | ZWJ),
            pict: b == PICTOGRAPH || self.pict && (EXTEND..=LINKER).contains(&b),
            emoji: self.pict && b == ZWJ,
            regional: b == REGIONAL && !self.regional,
        };
    }
}

/// Length in bytes and width of the cluster that starts `s`, which must not be empty.
pub fn cluster(s: &str) -> (usize, usize) {
    let b = s.as_bytes();
    match b[0] {
        0x20..0x7F if b.len() == 1 || b[1] < 0x80 => return (1, 1),
        b'\r' => return (if b.get(1) == Some(&b'\n') { 2 } else { 1 }, 0),
        0..0x20 | 0x7F => return (1, 0),
        _ => {}
    }
    let mut chars = s.char_indices();
    let first = chars.next().map_or(0, |(_, c)| record(c as u32));
    let mut state = Joiner::new(first >> 2);
    let mut width = first & 3;
    for (i, c) in chars {
        let r = record(c as u32);
        let class = r >> 2;
        if !state.joins(class) {
            return (i, width as usize);
        }
        let widens = c == '\u{FE0F}'
            || class == PICTOGRAPH && state.emoji
            || state.pict && is_skin_tone(c)
            || state.class == PREPEND && r & 3 == 2;
        if width == 1 && widens {
            width = 2;
        }
        state.advance(class);
    }
    (s.len(), width as usize)
}

/// Columns of `s` by the Unicode tables alone.
pub fn width(s: &str) -> usize {
    let mut n = 0;
    let mut rest = s;
    while !rest.is_empty() {
        let run = plain_ascii(rest);
        if run > 0 {
            n += run;
            rest = &rest[run..];
        } else {
            let (len, w) = cluster(rest);
            n += w;
            rest = &rest[len..];
        }
    }
    n
}

/// Length of the leading printable ASCII, without a last character that something may join.
pub(crate) fn plain_ascii(s: &str) -> usize {
    let b = s.as_bytes();
    let printable = |c: &u8| (0x20..0x7F).contains(c);
    let mut n = 0;
    // Whole blocks first: this loop has no early exit, so the compiler can vectorize it.
    for block in b.as_chunks::<32>().0 {
        if block.iter().fold(false, |bad, c| bad | !printable(c)) {
            break;
        }
        n += 32;
    }
    n += b[n..].iter().take_while(|c| printable(c)).count();
    if n > 0 && n < b.len() && b[n] >= 0x80 && plain_one(&b[n..]) == 0 {
        n -= 1;
    }
    n
}

/// Length of a character that is known to take one column and to join nothing, or 0.
pub(crate) fn plain_one(b: &[u8]) -> usize {
    match *b {
        [0xE2, 0x94 | 0x95, ..] | [0xE2, 0x96, 0x80..=0x9F, ..] => 3,
        [0xC2, 0xA0..=0xBF, ..] => {
            if matches!(b[1], 0xA9 | 0xAD | 0xAE) {
                0
            } else {
                2
            }
        }
        [0xC3..=0xCB | 0xCE..=0xD1, _, ..] => 2,
        _ => 0,
    }
}

fn is_skin_tone(c: char) -> bool {
    ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
}

fn is_devanagari_base(c: u32) -> bool {
    matches!(c, 0x915..=0x939 | 0x958..=0x95F | 0x978..=0x97F | 0x11B0A)
}

fn is_devanagari_virama(c: u32) -> bool {
    matches!(c, 0x94D | 0x1CF5 | 0x1CF6)
}

fn is_conjunct_linker(c: u32) -> bool {
    matches!(
        c,
        0x94D
            | 0x9CD
            | 0xACD
            | 0xB4D
            | 0xC4D
            | 0xD4D
            | 0x1039
            | 0x17D2
            | 0x1A60
            | 0x1B44
            | 0x1BAB
            | 0x1CF5
            | 0x1CF6
            | 0xA9C0
            | 0xAAF6
            | 0x10A3F
            | 0x11133
            | 0x113D0
            | 0x1193E
            | 0x11A3A
            | 0x11A47
            | 0x11A99
            | 0x11F42
    )
}

fn is_hangul_lead(c: u32) -> bool {
    matches!(c, 0x1100..=0x115F | 0xA960..=0xA97C)
}

/// Columns of one cluster drawn as a whole.
fn joined_width(s: &str, wide: bool) -> usize {
    let mut chars = s.chars();
    let Some(first) = chars.next() else { return 0 };
    let mut w = scalar_width(first);
    if chars.as_str().is_empty() {
        return w;
    }
    let c0 = first as u32;
    let mut seen = w > 0;
    let mut regional = matches!(c0, 0x1F1E6..=0x1F1FF);
    let hangul = is_hangul_lead(c0);
    let mut linker = is_conjunct_linker(c0);
    let mut virama = is_devanagari_virama(c0);
    let mut widen = false;
    let base = if wide || regional { 0 } else { cluster(s).1 };
    for ch in chars {
        let c = ch as u32;
        let cw = scalar_width(ch);
        if wide
            && cw > 0
            && !is_skin_tone(ch)
            && !(linker && c == 0x930)
            && !(hangul && c == 0x1160)
        {
            widen = true;
        }
        if matches!(c, 0x200D | 0xFE0E) {
        } else if c == 0xFE0F {
            if seen && w == 1 {
                w = 2;
            }
        } else if is_conjunct_linker(c) {
            linker = true;
            virama = is_devanagari_virama(c);
            if !seen && cw > 0 {
                (w, seen) = (cw, true);
            }
        } else if regional && matches!(c, 0x1F1E6..=0x1F1FF) {
            w = w.max(2);
            seen = true;
            regional = false;
        } else if !seen && cw > 0 {
            (w, seen) = (cw, true);
            if linker && is_devanagari_base(c) {
                (linker, virama) = (false, false);
            }
        } else if is_skin_tone(ch) {
            if !wide && base == 2 {
                w = 2;
            }
        } else if linker && is_devanagari_base(c) && cw > 0 {
            if virama && c != 0x930 {
                w += cw;
            }
            (linker, virama) = (false, false);
        }
    }
    if wide && widen {
        w = w.max(2);
    }
    if wide { w } else { w.max(base) }
}

/// Columns of the single cluster `s` on a terminal that counts by `method`.
pub fn cluster_width(s: &str, method: WidthMethod) -> usize {
    let mut chars = s.chars();
    let Some(first) = chars.next() else { return 0 };
    if chars.as_str().is_empty() {
        return scalar_width(first);
    }
    match method {
        WidthMethod::Wcwidth => s.chars().map(scalar_width).sum(),
        WidthMethod::NoZwj => s
            .split('\u{200D}')
            .filter(|p| !p.is_empty())
            .map(|p| joined_width(p, false))
            .sum(),
        _ => joined_width(s, method == WidthMethod::UnicodeWide),
    }
}

/// Columns of `s` on a terminal that counts by `method`.
pub fn width_with(s: &str, method: WidthMethod) -> usize {
    let mut n = 0;
    let mut rest = s;
    while !rest.is_empty() {
        let run = plain_ascii(rest);
        if run > 0 {
            n += run;
            rest = &rest[run..];
        } else {
            let (len, _) = cluster(rest);
            n += cluster_width(&rest[..len], method);
            rest = &rest[len..];
        }
    }
    n
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cut {
    Right,
    Middle,
}

/// Whether `c` would become part of an ellipsis written before it.
fn joins_ellipsis(c: char) -> bool {
    let mut probe = String::from("…");
    probe.push(c);
    cluster(&probe).0 > 3
}

/// Whether an ellipsis would become part of `c`.
fn swallows_ellipsis(c: char) -> bool {
    let mut probe = String::from(c);
    probe.push('…');
    !c.is_ascii() && cluster(&probe).0 > c.len_utf8()
}

/// Length of the longest prefix within `cols` columns that an ellipsis can follow.
fn head(s: &str, cols: usize, method: WidthMethod) -> usize {
    let (mut at, mut used, mut keep) = (0, 0, 0);
    while at < s.len() {
        let (len, _) = cluster(&s[at..]);
        let part = &s[at..at + len];
        let w = cluster_width(part, method);
        if used + w > cols {
            break;
        }
        at += len;
        used += w;
        if part != " " && !part.chars().next_back().is_some_and(swallows_ellipsis) {
            keep = at;
        }
    }
    keep
}

/// Start of the longest suffix within `cols` columns that can follow an ellipsis.
fn tail(s: &str, total: usize, cols: usize, method: WidthMethod) -> usize {
    let (mut at, mut left) = (0, total);
    while at < s.len() && left > cols {
        let (len, _) = cluster(&s[at..]);
        left = left.saturating_sub(cluster_width(&s[at..at + len], method));
        at += len;
    }
    while let Some(c) = s[at..].chars().next() {
        let (len, _) = cluster(&s[at..]);
        if !(c == ' ' && len == 1 || joins_ellipsis(c)) {
            break;
        }
        at += len;
    }
    at
}

/// `s` in at most `cols` columns, with an ellipsis where it was cut.
pub fn fit_with(s: &str, cols: usize, cut: Cut, method: WidthMethod) -> String {
    if cols == 0 {
        return String::new();
    }
    let total = width_with(s, method);
    if total <= cols {
        return s.into();
    }
    let room = cols - 1;
    let back = if cut == Cut::Middle { room / 2 } else { 0 };
    let front = head(s, room - back, method);
    let rest = match cut {
        Cut::Right => s.len(),
        Cut::Middle => tail(s, total, back, method),
    };
    format!("{}…{}", &s[..front], &s[rest..])
}

pub fn fit(s: &str, cols: usize, cut: Cut) -> String {
    fit_with(s, cols, cut, WidthMethod::Unicode)
}
