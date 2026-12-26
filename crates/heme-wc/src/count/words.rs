//! Words and characters (`count/words.blood`).
use super::{Counts, Encoding, Wants, newlines, skip_ascii};
use crate::simd::{Block, load};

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
    let mut wrong = Block::splat(0);
    let mut starts = Block::splat(0);
    for at in (at..at + len).step_by(64) {
        let before = |n: usize| load(d, at - n);
        let second = load(d, at).high(&SECOND_HIGH);
        let first = before(1);
        let special = first
            .high(&FIRST_HIGH)
            .and(first.low(&FIRST_LOW))
            .and(second);
        let third = before(2).minus(0xdf).or(before(3).minus(0xef)).set();
        wrong = wrong.or(special.xor(third.and(Block::splat(0x80))));
        starts = starts.add(second.and(Block::splat(1)));
    }
    (wrong.set().mask() == 0).then(|| starts.sum())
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

/// The classes of the complete scalars that start in the block at `at`. Reads 3 bytes past it.
#[inline(always)]
pub fn starts(d: &[u8], at: usize, low: &[u8; 16]) -> Block {
    let v = load(d, at);
    let continues = |n: usize| load(d, at + n).range(0x80, 0xbf);
    v.high(&START_HIGH)
        .and(v.low(low))
        .and(load(d, at + 1).high(&START_SECOND))
        .and(continues(2).or(Block::splat(0x61)))
        .and(continues(3).or(Block::splat(0x67)))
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
        let mut none = Block::splat(0);
        let mut unfit = 0;
        for at in (cur..next).step_by(64) {
            let ok = starts(d, at, low);
            none = none.add(ok.set().and(Block::splat(1)));
            if GLIBC && ok.any_high() {
                let mut long = ok.has(0x80).mask();
                while long != 0 {
                    let i = at + long.trailing_zeros() as usize;
                    long &= long - 1;
                    unfit += u64::from(!is_long(&d[i..i + 6]));
                }
            }
        }
        chars += none.sum() - unfit;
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
#[inline(always)]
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
        if !load(d, at).any_high() {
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
pub fn ascii_space(v: Block) -> Block {
    v.low(&ASCII_SPACE).eq(v)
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
    lanes: Block,
    blocks: u32,
    pub total: u64,
}

impl Lines {
    pub fn new() -> Lines {
        Lines {
            lanes: Block::splat(0),
            blocks: 0,
            total: 0,
        }
    }
    #[inline(always)]
    fn add(&mut self, v: Block) {
        self.lanes = self.lanes.add(v.is(b'\n').and(Block::splat(1)));
        self.blocks += 1;
        if self.blocks == 255 {
            self.flush();
        }
    }
    pub fn flush(&mut self) {
        self.total += self.lanes.sum();
        self.lanes = Block::splat(0);
        self.blocks = 0;
    }
}

#[inline(always)]
pub fn scan(c: &mut Counts, d: &[u8], w: Wants) {
    if c.enc == Encoding::Single {
        return scan_single(c, d, w.lines);
    }
    if !w.chars {
        return scan_utf8(c, d, w.lines);
    }
    if c.pending.need == 0 && d.is_ascii() {
        c.chars = c.chars.saturating_add(d.len() as u64);
        return scan_single(c, d, w.lines);
    }
    let mut chars = Counts {
        pending: c.pending,
        ..Counts::new(c.enc)
    };
    scan_utf8(c, d, w.lines);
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
#[inline(always)]
pub fn scan_single(c: &mut Counts, d: &[u8], lines: bool) {
    let (mut words, mut before) = (0, u64::from(c.in_word));
    let mut found = Lines::new();
    let (blocks, tail) = d.as_chunks::<64>();
    for b in blocks {
        let v = Block::load(b);
        if lines {
            found.add(v);
        }
        words += word_starts(!ascii_space(v).or(v.is(0xa0)).mask(), &mut before);
    }
    found.flush();
    c.lines = c.lines.saturating_add(found.total);
    c.words = c.words.saturating_add(words);
    c.in_word = before != 0;
    c.steps(
        tail,
        Wants {
            lines,
            ..ONLY_WORDS
        },
    );
}

/// Words of UTF-8 text, and maybe lines.
///
/// Everything but white space is part of a word, broken sequences too, and the lead byte of white
/// space always starts a new sequence, so nothing has to be decoded. The last 6 bytes are left to
/// `step`, which notes a scalar that goes on in the next chunk.
#[inline(always)]
pub fn scan_utf8(c: &mut Counts, d: &[u8], lines: bool) {
    let w = Wants {
        lines,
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
        let v = load(d, at);
        // Only these lead bytes start white space: C2 and E1 to E3.
        if v.any_high() && v.is(0xc2).or(v.range(0xe1, 0xe3)).any_high() {
            at = scan_wide(d, at, end, lines, &mut words, &mut before, &mut found);
            continue;
        }
        if lines {
            found.add(v);
        }
        words += word_starts(!ascii_space(v).mask(), &mut before);
        at += 64;
    }
    found.flush();
    c.lines = c.lines.saturating_add(found.total);
    c.words = c.words.saturating_add(words);
    c.in_word = before != 0;
    c.steps(&d[at..], w);
}

/// Marks the lead bytes of the 19 kinds of white space outside ASCII, by three table steps: those
/// of two bytes (`C2 A0`) and of three.
#[inline(always)]
pub fn wide_space(d: &[u8], at: usize, v: Block) -> (u64, u64) {
    const FIRST_HIGH: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80, 0, 0x3f, 0];
    const FIRST_LOW: [u8; 16] = [0, 0x20, 0x9e, 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    const SECOND_HIGH: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0x1f, 0x20, 0x80, 0, 0, 0, 0, 0];
    const SECOND_LOW: [u8; 16] = [0x93, 0x0c, 0, 0, 0, 0, 0, 0, 0, 0, 0x20, 0, 0, 0, 0, 0];
    const THIRD_HIGH: [u8; 16] = [0, 0, 0, 0, 0, 0, 0, 0, 0x23, 0x04, 0x18, 0, 0, 0, 0, 0];
    const THIRD_LOW: [u8; 16] = [0x2b, 2, 2, 2, 2, 2, 2, 2, 0x12, 0x12, 2, 0, 0, 0, 0, 0x14];
    let (second, third) = (load(d, at + 1), load(d, at + 2));
    let pair = v.high(&FIRST_HIGH).and(v.low(&FIRST_LOW));
    let pair = pair
        .and(second.high(&SECOND_HIGH))
        .and(second.low(&SECOND_LOW));
    let triple = pair.and(third.high(&THIRD_HIGH)).and(third.low(&THIRD_LOW));
    (pair.has(0x80).mask(), triple.set().mask())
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
#[cfg_attr(not(target_arch = "x86_64"), inline(never))]
#[cfg_attr(target_arch = "x86_64", inline(always))]
pub fn scan_wide(
    d: &[u8],
    mut at: usize,
    end: usize,
    lines: bool,
    words: &mut u64,
    before: &mut u64,
    found: &mut Lines,
) -> usize {
    // The bytes of white space that began in the block before.
    let mut carry = 0;
    while at + 64 <= end {
        let v = load(d, at);
        if carry == 0 && !v.any_high() {
            return at;
        }
        if lines {
            found.add(v);
        }
        let (two, three) = wide_space(d, at, v);
        let (wide, next) = wide_bytes(two, three);
        *words += word_starts(!(ascii_space(v).mask() | carry | wide), before);
        carry = next;
        at += 64;
    }
    // `step` must not start inside of it.
    at + carry.count_ones() as usize
}
