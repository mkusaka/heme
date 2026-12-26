//! Comparison under the white-space and case rules: equality in one pass without copies, and the
//! folded text whose lines are compared when there is a difference.
use crate::compare::{Rules, Space};
use heme_simd::U8x32;
use memchr::memchr;

/// White space within a line.
#[inline(always)]
pub fn is_white(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | 11 | 12)
}

fn equal_ignoring_case(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut at = 0;
    while a.len() - at >= 64 {
        let low = |d: &[u8], i: usize| U8x32::load(d, at + i).to_ascii_lower();
        let e = |i: usize| low(a, i).eq(low(b, i));
        if !(e(0) & e(32)).all() {
            return false;
        }
        at += 64;
    }
    a[at..].eq_ignore_ascii_case(&b[at..])
}

/// What follows the first bytes that differ.
enum Step {
    Differ,
    /// White space that does not count.
    Space,
    /// The same up to the end of the line.
    Line,
}

/// Skips white space on both sides at `i` and `j`. `after_white` says that the equal text before
/// ended in white space.
#[inline(always)]
fn step(a: &[u8], i: &mut usize, b: &[u8], j: &mut usize, space: Space, after_white: bool) -> Step {
    let (i0, j0) = (*i, *j);
    while *i < a.len() && is_white(a[*i]) {
        *i += 1;
    }
    while *j < b.len() && is_white(b[*j]) {
        *j += 1;
    }
    if *i == i0 && *j == j0 {
        return Step::Differ;
    }
    let ends = |d: &[u8], at: usize| at == d.len() || d[at] == b'\n';
    if ends(a, *i) && ends(b, *j) {
        *i += usize::from(*i < a.len());
        *j += usize::from(*j < b.len());
        return Step::Line;
    }
    let one_sided = !after_white && (*i == i0 || *j == j0);
    if space == Space::Trailing || space == Space::Change && one_sided {
        Step::Differ
    } else {
        Step::Space
    }
}

fn same_with_space<const CASE: bool>(a: &[u8], b: &[u8], space: Space) -> bool {
    let fold = |v: U8x32| if CASE { v.to_ascii_lower() } else { v };
    let one = |x: u8, y: u8| x == y || CASE && x.eq_ignore_ascii_case(&y);
    let (mut i, mut j) = (0, 0);
    let mut line_start = true;
    let mut after_white = false;
    while i < a.len() && j < b.len() {
        let from = i;
        loop {
            if a.len() - i >= 32 && b.len() - j >= 32 {
                let d = !fold(U8x32::load(a, i))
                    .eq(fold(U8x32::load(b, j)))
                    .bitmask();
                let n = d.trailing_zeros() as usize;
                i += n;
                j += n;
                if n < 32 {
                    break;
                }
            } else if i < a.len() && j < b.len() && one(a[i], b[j]) {
                i += 1;
                j += 1;
            } else {
                break;
            }
        }
        if i > from {
            line_start = a[i - 1] == b'\n';
            after_white = is_white(a[i - 1]);
        }
        if i == a.len() || j == b.len() {
            break;
        }
        match step(a, &mut i, b, &mut j, space, after_white) {
            Step::Differ => return false,
            Step::Space => line_start = false,
            Step::Line => line_start = true,
        }
        after_white = false;
    }
    if !line_start {
        // One side ends here; the other may still have white space and a newline.
        for (d, at) in [(a, &mut i), (b, &mut j)] {
            while *at < d.len() && is_white(d[*at]) {
                *at += 1;
            }
            *at += usize::from(*at < d.len() && d[*at] == b'\n');
        }
    }
    i == a.len() && j == b.len()
}

/// Whether both texts have the same lines under the rules, except the one about blank lines.
pub fn same_lines(a: &[u8], b: &[u8], r: Rules) -> bool {
    match (r.space, r.ignore_case) {
        (Space::Exact, false) => a == b,
        (Space::Exact, true) => equal_ignoring_case(a, b),
        (space, false) => same_with_space::<false>(a, b, space),
        (space, true) => same_with_space::<true>(a, b, space),
    }
}

/// The first ASCII capital, or the length.
pub fn find_upper(d: &[u8]) -> usize {
    let mut at = 0;
    while d.len() - at >= 64 {
        let u = |i: usize| U8x32::load(d, at + i).in_range(b'A', b'Z');
        if (u(0) | u(32)).any() {
            break;
        }
        at += 64;
    }
    let rest = d[at..].iter().position(u8::is_ascii_uppercase);
    rest.map_or(d.len(), |i| at + i)
}

/// A copy in lower case, made in pieces that stay in the first cache. Nothing before `first` needs
/// a change.
pub fn lower_copy(d: &[u8], first: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(d.len());
    out.extend_from_slice(&d[..first]);
    for piece in d[first..].chunks(32768) {
        let at = out.len();
        out.extend_from_slice(piece);
        out[at..].make_ascii_lowercase();
    }
    out
}

/// Where [`squeeze`] writes.
struct Squeezed<'a> {
    out: Vec<u8>,
    at: usize,
    starts: &'a mut Vec<usize>,
    /// A run of white space that was read and not written yet.
    pending: bool,
}

impl Squeezed<'_> {
    #[inline(always)]
    fn byte(&mut self, b: u8) {
        self.out[self.at] = b;
        self.at += 1;
    }
    #[inline(always)]
    fn text(&mut self) {
        if self.pending {
            self.pending = false;
            self.byte(b' ');
        }
    }
    #[inline(always)]
    fn newline(&mut self) {
        self.pending = false;
        self.byte(b'\n');
        self.starts.push(self.at);
    }
    /// Writes 32 bytes, of which only `n` count. The others are overwritten or cut off later.
    #[inline(always)]
    fn wide(&mut self, v: U8x32, n: usize) {
        v.store(&mut self.out, self.at);
        self.at += n;
    }
    /// One byte that is no plain text.
    #[inline(always)]
    fn other<const COLLAPSE: bool>(&mut self, b: u8) {
        if b == b'\n' {
            self.newline();
        } else if is_white(b) {
            self.pending = COLLAPSE;
        } else {
            self.text();
            self.byte(b);
        }
    }
}

/// Drops white space, or with `COLLAPSE` makes one space of every run that has text after it.
/// Every line ends in a newline afterwards.
fn squeeze<const COLLAPSE: bool>(d: &[u8], starts: &mut Vec<usize>) -> Vec<u8> {
    let mut w = Squeezed {
        out: vec![0; d.len() + 1],
        at: 0,
        starts,
        pending: false,
    };
    let mut base = 0;
    // The output never gets ahead of the input, so 32 bytes always fit.
    while d.len() - base >= 64 {
        let v = U8x32::load(d, base);
        let low = v.le(b' ').bitmask();
        let mut special = low;
        if COLLAPSE {
            // A single space between two other bytes of this block stays as it is.
            let before = low << 1 | u32::from(w.pending);
            let spaces = v.eq(b' ').bitmask();
            special &= !(spaces & 0x7fff_fffe & !before & !(low >> 1));
        }
        let mut from = 0;
        while special != 0 {
            let at = special.trailing_zeros() as usize;
            if at > from {
                w.text();
                w.wide(U8x32::load(d, base + from), at - from);
            }
            w.other::<COLLAPSE>(d[base + at]);
            from = at + 1;
            special &= special - 1;
        }
        if from < 32 {
            w.text();
            w.wide(
                if from == 0 {
                    v
                } else {
                    U8x32::load(d, base + from)
                },
                32 - from,
            );
        }
        base += 32;
    }
    for b in &d[base..] {
        w.other::<COLLAPSE>(*b);
    }
    if d.last().is_some_and(|b| *b != b'\n') {
        w.newline();
    }
    let Squeezed { mut out, at, .. } = w;
    out.truncate(at);
    out
}

/// Drops white space at the end of lines. Text without any is copied in long runs.
fn trim_ends(d: &[u8], starts: &mut Vec<usize>) -> Vec<u8> {
    let mut out = Vec::with_capacity(d.len() + 1);
    let (mut at, mut run) = (0, 0);
    while at < d.len() {
        let nl = memchr(b'\n', &d[at..]).map_or(d.len(), |i| at + i);
        if nl < d.len() && (nl == at || !is_white(d[nl - 1])) {
            starts.push(out.len() + nl + 1 - run);
        } else {
            let text = d[at..nl].iter().rposition(|b| !is_white(*b));
            out.extend_from_slice(&d[run..text.map_or(at, |i| at + i + 1)]);
            out.push(b'\n');
            starts.push(out.len());
            run = d.len().min(nl + 1);
        }
        at = nl + 1;
    }
    out.extend_from_slice(&d[run..]);
    out
}

/// The text to compare under a white-space rule, and its line starts. `lines` is a guess.
pub fn folded(d: &[u8], r: Rules, lines: usize) -> (Vec<u8>, Vec<usize>) {
    let mut starts = Vec::with_capacity(lines + 1);
    starts.push(0);
    let mut out = match r.space {
        Space::Change => squeeze::<true>(d, &mut starts),
        Space::All => squeeze::<false>(d, &mut starts),
        Space::Trailing | Space::Exact => trim_ends(d, &mut starts),
    };
    if r.ignore_case {
        let first = find_upper(&out);
        out[first..].make_ascii_lowercase();
    }
    (out, starts)
}
