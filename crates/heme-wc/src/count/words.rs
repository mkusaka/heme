//! Words and characters (`count/words.blood`).
use super::{Counts, Encoding, Wants, newlines, skip_ascii};
use heme_simd::{M8x64, U8x64};

/// The most bytes checked at once: 255 blocks, so that the lanes that count do not overflow.
pub const SPAN: usize = 255 * 64;

/// Checks a span as Keiser and Lemire describe it, and counts its scalars in the same pass: bit 0
/// of the table for the high nibble marks every byte that does not continue a scalar. `None` when
/// a byte of `d[at..at + len]` is wrong, with scalars that began up to 3 bytes earlier included.
#[inline(always)]
pub fn check_span(d: &[u8], at: usize, len: usize) -> Option<u64> {
    const FIRST_HIGH: [u8; 16] = [
        2, 2, 2, 2, 2, 2, 2, 2, 0x80, 0x80, 0x80, 0x80, 0x21, 0x01, 0x15, 0x49,
    ];
    const FIRST_LOW: [u8; 16] = [
        0xe7, 0xa3, 0x83, 0x83, 0x8b, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xcb, 0xdb, 0xcb,
        0xcb,
    ];
    const SECOND_HIGH: [u8; 16] = [1, 1, 1, 1, 1, 1, 1, 1, 0xe6, 0xae, 0xba, 0xba, 1, 1, 1, 1];
    debug_assert!(at >= 3 && len <= SPAN && len.is_multiple_of(64));
    let [first_high, first_low, second_high] =
        [&FIRST_HIGH, &FIRST_LOW, &SECOND_HIGH].map(U8x64::table);
    let mut wrong = U8x64::splat(0);
    let mut starts = U8x64::splat(0);
    // Every window starts with the three bytes before its block.
    for w in d[at - 3..at + len].windows(67).step_by(64) {
        let w: &[u8; 67] = w.try_into().expect("a window of 67");
        let second = U8x64::load(w, 3).high_nibbles(second_high);
        let first = U8x64::load(w, 2);
        let special = first.high_nibbles(first_high) & first.low_nibbles(first_low) & second;
        let long = U8x64::load(w, 1).sat_sub(U8x64::splat(0xdf))
            | U8x64::load(w, 0).sat_sub(U8x64::splat(0xef));
        wrong |= special ^ (!long.eq(0)).select_u8(0x80, 0);
        starts += second & U8x64::splat(1);
    }
    wrong.eq(0).all().then(|| starts.sum())
}

/// Tables that classify the first two bytes of a scalar. A class survives if the scalar is
/// complete:
/// - `0x01`: ASCII; `0x20`, `0x40`: two bytes
/// - `0x02`, `0x04`: three bytes, with the second from `A0` on or below
/// - `0x08`, `0x10`: four bytes, with the second from `90` on or below
/// - `0x80`: maybe five or six bytes, which only glibc knows
pub const START_HIGH: [u8; 16] = [1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0x20, 0x40, 0x06, 0x98];
pub const START_LOW: [u8; 16] = [
    0x4b, 0x5f, 0x7f, 0x7f, 0x77, 0x67, 0x67, 0x67, 0x67, 0x67, 0x67, 0x67, 0x67, 0x65, 0x67, 0x67,
];
const START_LOW_GLIBC: [u8; 16] = [
    0x4b, 0x5f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0xe7, 0xe7, 0xe7, 0xe7, 0xe7, 0xe5, 0x67, 0x67,
];
const START_SECOND: [u8; 16] = [1, 1, 1, 1, 1, 1, 1, 1, 0xf5, 0xed, 0xeb, 0xeb, 1, 1, 1, 1];

/// The classes of the complete scalars that start in the first 64 bytes of `w`.
#[inline(always)]
pub fn starts(w: &[u8; 67], low: &[u8; 16]) -> U8x64 {
    let v = U8x64::load(w, 0);
    let continues = |n: usize| U8x64::load(w, n).in_range(0x80, 0xbf).to_u8();
    v.high_nibbles(U8x64::table(&START_HIGH))
        & v.low_nibbles(U8x64::table(low))
        & U8x64::load(w, 1).high_nibbles(U8x64::table(&START_SECOND))
        & (continues(2) | U8x64::splat(0x61))
        & (continues(3) | U8x64::splat(0x67))
}

/// Counts the complete scalars in blocks from `at` to about `stop`, whatever is between them: a
/// broken sequence never hides a valid start. Returns also where the last scalar ends.
#[inline(always)]
pub fn count_chars(d: &[u8], at: usize, stop: usize) -> (usize, u64) {
    const GLIBC: bool = cfg!(target_os = "linux");
    let low = if GLIBC { &START_LOW_GLIBC } else { &START_LOW };
    let stop = stop.min(d.len().saturating_sub(8));
    if stop < at + 64 {
        return (at, 0);
    }
    let end = at + (stop - at) / 64 * 64;
    let mut chars = 0;
    let mut cur = at;
    while cur < end {
        let next = (cur + SPAN).min(end);
        let mut none = U8x64::splat(0);
        let mut unfit = 0;
        // Every window goes on behind its block, as far as a scalar can.
        for w in d[cur..next + 5].windows(69).step_by(64) {
            let w: &[u8; 69] = w.try_into().expect("a window of 69");
            let ok = starts(w.first_chunk().expect("it is longer"), low);
            // A lane that is set counts as -1.
            none -= ok.eq(0).to_u8();
            if GLIBC && ok.any_high() {
                let mut long = ok.high().bitmask();
                while long != 0 {
                    let i = long.trailing_zeros() as usize;
                    long &= long - 1;
                    unfit += u64::from(!is_long(&w[i..i + 6]));
                }
            }
        }
        chars += (next - cur) as u64 - none.sum() - unfit;
        cur = next;
    }
    // The last scalar may go on behind the last block.
    let limit = (cur + 5).min(d.len());
    while cur < limit && d[cur] & 0xc0 == 0x80 {
        cur += 1;
    }
    (cur, chars)
}

/// Whether `b` starts with a scalar of five or six bytes whose first four are known to fit.
fn is_long(b: &[u8]) -> bool {
    let continues = |b: u8| b & 0xc0 == 0x80;
    continues(b[4])
        && match b[0] {
            0xf8 => b[1] >= 0x88,
            0xfc => b[1] >= 0x84 && continues(b[5]),
            0xfd => continues(b[5]),
            _ => true,
        }
}

const ONLY_CHARS: Wants = Wants {
    lines: false,
    words: false,
    chars: true,
    bytes: false,
    max_line: false,
};

/// UTF-8 characters, and maybe lines. ASCII is skipped; the spans between grow while there is
/// none, so that sparse text goes back to skipping soon.
#[inline(never)]
pub fn scan_chars(c: &mut Counts, d: &[u8], lines: bool) {
    if lines {
        c.lines = c.lines.saturating_add(newlines(d));
    }
    let mut at = 0;
    while at < d.len() && c.pending.need > 0 {
        c.step(d[at], ONLY_CHARS);
        at += 1;
    }
    let first = skip_ascii(d, at);
    let mut chars = (first - at) as u64;
    at = first;
    let mut span = 256;
    while d.len() - at >= 72 {
        if !U8x64::load(d, at).any_high() {
            let next = skip_ascii(d, at + 64);
            chars += (next - at) as u64;
            at = next;
            span = 256;
            continue;
        }
        let (next, n) = count_chars(d, at, at + span.max(64));
        chars += n;
        at = next;
        span = (span * 4).min(65536);
    }
    c.chars = c.chars.saturating_add(chars);
    for &b in &d[at..] {
        c.step(b, ONLY_CHARS);
    }
}

const ASCII_SPACE: [u8; 16] = [0x20, 0, 0, 0, 0, 0, 0, 0, 0, 9, 10, 11, 12, 13, 0, 0];

#[inline(always)]
pub fn ascii_space(v: U8x64) -> M8x64 {
    v.low_nibbles(U8x64::table(&ASCII_SPACE)).eq(v)
}

/// The number of runs that start in `word`, given whether the byte before it is part of one.
#[inline(always)]
pub fn word_starts(word: u64, before: &mut u64) -> u64 {
    let starts = word & !(word << 1 | *before);
    *before = word >> 63;
    starts.count_ones().into()
}

/// Newlines counted in lanes, which are summed before they overflow.
pub struct Lines {
    lanes: U8x64,
    blocks: u32,
    pub total: u64,
}

impl Lines {
    pub fn new() -> Lines {
        Lines {
            lanes: U8x64::splat(0),
            blocks: 0,
            total: 0,
        }
    }
    #[inline(always)]
    fn add(&mut self, v: U8x64) {
        // A lane that is set counts as -1.
        self.lanes -= v.eq(b'\n').to_u8();
        self.blocks += 1;
        if self.blocks == 255 {
            self.flush();
        }
    }
    pub fn flush(&mut self) {
        self.total += self.lanes.sum();
        self.lanes = U8x64::splat(0);
        self.blocks = 0;
    }
}

#[inline(always)]
pub fn scan(c: &mut Counts, d: &[u8], w: Wants) {
    type Scan = fn(&mut Counts, &[u8]);
    let (single, utf8): (Scan, Scan) = if w.lines {
        (scan_single::<true>, scan_utf8::<true>)
    } else {
        (scan_single::<false>, scan_utf8::<false>)
    };
    if c.enc == Encoding::Single {
        return single(c, d);
    }
    if !w.chars {
        return utf8(c, d);
    }
    if c.pending.need == 0 && d.is_ascii() {
        c.chars = c.chars.saturating_add(d.len() as u64);
        return single(c, d);
    }
    let mut chars = Counts {
        pending: c.pending,
        ..Counts::new(c.enc)
    };
    utf8(c, d);
    scan_chars(&mut chars, d, false);
    c.chars = c.chars.saturating_add(chars.chars);
}

const ONLY_WORDS: Wants = Wants {
    lines: false,
    words: true,
    chars: false,
    bytes: false,
    max_line: false,
};

/// Words where a byte is a character, and maybe lines.
#[inline(never)]
pub fn scan_single<const LINES: bool>(c: &mut Counts, d: &[u8]) {
    let (mut words, mut before) = (0, u64::from(c.in_word));
    let mut found = Lines::new();
    let (blocks, tail) = d.as_chunks::<64>();
    for b in blocks {
        let v = U8x64::load(b, 0);
        if LINES {
            found.add(v);
        }
        words += word_starts(!(ascii_space(v) | v.eq(0xa0)).bitmask(), &mut before);
    }
    found.flush();
    c.lines = c.lines.saturating_add(found.total);
    c.words = c.words.saturating_add(words);
    c.in_word = before != 0;
    c.steps(
        tail,
        Wants {
            lines: LINES,
            ..ONLY_WORDS
        },
    );
}

/// Words of UTF-8 text, and maybe lines.
///
/// Everything but white space is part of a word, broken sequences too, and the lead byte of white
/// space always starts a new sequence, so nothing has to be decoded. The last 6 bytes are left to
/// `step`, which notes a scalar that goes on in the next chunk.
#[inline(never)]
pub fn scan_utf8<const LINES: bool>(c: &mut Counts, d: &[u8]) {
    let w = Wants {
        lines: LINES,
        ..ONLY_WORDS
    };
    let mut at = 0;
    while at < d.len() && c.pending.need > 0 {
        c.steps(&d[at..=at], w);
        at += 1;
    }
    let end = d.len().saturating_sub(6);
    let (mut words, mut before) = (0, u64::from(c.in_word));
    let mut found = Lines::new();
    while at + 64 <= end {
        let v = U8x64::load(d, at);
        // Only these lead bytes start white space: C2 and E1 to E3.
        if v.any_high() && (v.eq(0xc2) | v.in_range(0xe1, 0xe3)).any() {
            // Vectors do not survive a call on x86-64. Counted now, the lanes need no copy in memory
            // for the whole loop. The state is copied for the same reason.
            found.flush();
            let mut state = (words, before, 0);
            at = scan_wide::<LINES>(d, at, end, &mut state.0, &mut state.1, &mut state.2);
            (words, before) = (state.0, state.1);
            found.total += state.2;
            continue;
        }
        if LINES {
            found.add(v);
        }
        words += word_starts(!ascii_space(v).bitmask(), &mut before);
        at += 64;
    }
    found.flush();
    c.lines = c.lines.saturating_add(found.total);
    c.words = c.words.saturating_add(words);
    c.in_word = before != 0;
    c.steps(&d[at..], w);
}

/// Marks the lead bytes of the 19 kinds of white space outside ASCII, by three table steps: those
/// of two bytes (`C2 A0`) and of three. `w` is the block with the two bytes behind it.
#[inline(always)]
pub fn wide_space(w: &[u8; 66]) -> (u64, u64) {
    const FIRST_HIGH: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80, 0, 0x3f, 0];
    const FIRST_LOW: [u8; 16] = [0, 0x20, 0x9e, 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    const SECOND_HIGH: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0x1f, 0x20, 0x80, 0, 0, 0, 0, 0];
    const SECOND_LOW: [u8; 16] = [0x93, 0x0c, 0, 0, 0, 0, 0, 0, 0, 0, 0x20, 0, 0, 0, 0, 0];
    const THIRD_HIGH: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0x23, 0x04, 0x18, 0, 0, 0, 0, 0];
    const THIRD_LOW: [u8; 16] = [0x2b, 2, 2, 2, 2, 2, 2, 2, 0x12, 0x12, 2, 0, 0, 0, 0, 0x14];
    let class = |v: U8x64, high: &[u8; 16], low: &[u8; 16]| {
        v.high_nibbles(U8x64::table(high)) & v.low_nibbles(U8x64::table(low))
    };
    let (second, third) = (U8x64::load(w, 1), U8x64::load(w, 2));
    let pair = class(U8x64::load(w, 0), &FIRST_HIGH, &FIRST_LOW)
        & class(second, &SECOND_HIGH, &SECOND_LOW);
    let triple = pair & class(third, &THIRD_HIGH, &THIRD_LOW);
    (pair.high().bitmask(), !triple.eq(0).bitmask())
}

/// All bytes of the white space whose lead bytes `two` and `three` mark, in this block and in the
/// next one.
#[inline(always)]
pub fn wide_bytes(two: u64, three: u64) -> (u64, u64) {
    (
        two | two << 1 | three | three << 1 | three << 2,
        (two >> 63) | (three >> 62 & 1) | ((three >> 63) * 3),
    )
}

/// The loop for blocks with white space outside ASCII. It goes on until a block is all ASCII.
#[inline(never)]
pub fn scan_wide<const LINES: bool>(
    d: &[u8],
    mut at: usize,
    end: usize,
    words: &mut u64,
    before: &mut u64,
    lines: &mut u64,
) -> usize {
    // The bytes of white space that began in the block before.
    let mut carry = 0;
    let (mut n, mut last) = (*words, *before);
    let mut found = Lines::new();
    // Every window goes on behind its block, as far as white space can.
    let part = d.get(at..end + 2).unwrap_or_default();
    for w in part.windows(66).step_by(64) {
        let w: &[u8; 66] = w.try_into().expect("a window of 66");
        let v = U8x64::load(w, 0);
        if carry == 0 && !v.any_high() {
            break;
        }
        if LINES {
            found.add(v);
        }
        let (two, three) = wide_space(w);
        let (wide, next) = wide_bytes(two, three);
        n += word_starts(!(ascii_space(v).bitmask() | carry | wide), &mut last);
        carry = next;
        at += 64;
    }
    found.flush();
    (*words, *before) = (n, last);
    *lines += found.total;
    // `step` must not start inside of it.
    at + carry.count_ones() as usize
}
