//! `wc`'s counting (`count.blood`): one pass that keeps a word, a line and a UTF-8 scalar across
//! chunk boundaries.
//!
//! In the single-byte locale a byte is a character and only printable ASCII has width; other
//! locales decode UTF-8. A word is a run of anything but white space, so controls and bytes that do
//! not decode are part of words. Blocks of 64 bytes are compared at once and read as bit masks;
//! `step` is the same walk one byte at a time, for chunk ends and for what the blocks leave out.
mod max_line;
mod width;
mod words;

use crate::simd::{Block, load};
use width::char_width;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding {
    /// `C` locale: every byte is a character.
    Single,
    Utf8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Wants {
    pub lines: bool,
    pub words: bool,
    pub chars: bool,
    pub bytes: bool,
    pub max_line: bool,
}

impl Wants {
    pub const STANDARD: Wants = Wants {
        lines: true,
        words: true,
        bytes: true,
        chars: false,
        max_line: false,
    };

    /// Whether the size of a regular file answers the question.
    pub fn is_size(&self, enc: Encoding) -> bool {
        let read = self.lines || self.words || self.max_line;
        !read && (self.bytes || self.chars) && (enc == Encoding::Single || !self.chars)
    }
    /// Whether neither words nor widths are needed besides characters.
    pub fn only_chars(&self) -> bool {
        self.chars && !self.words && !self.max_line
    }
    pub fn only_lines(&self) -> bool {
        self.lines && !self.words && !self.chars && !self.max_line
    }
}

/// The scalar that is being put together. Its lead byte is one encoding error if it cannot go on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Pending {
    /// How many bytes are missing.
    need: u8,
    cp: u32,
    /// The range of the next byte.
    lo: u8,
    hi: u8,
}

impl Pending {
    const NONE: Pending = Pending {
        need: 0,
        cp: 0,
        lo: 0x80,
        hi: 0xbf,
    };

    /// What `b` opens as the first byte of a scalar.
    ///
    /// glibc's `mbrtowc` also accepts values above U+10FFFF, up to 31 bits, so Linux does too.
    #[inline(always)]
    fn open(b: u8) -> Pending {
        const GLIBC: bool = cfg!(target_os = "linux");
        let (need, bits, lo, hi) = match b {
            0xc2..=0xdf => (1, 31, 0x80, 0xbf),
            0xe0 => (2, 15, 0xa0, 0xbf),
            0xed => (2, 15, 0x80, 0x9f),
            0xe1..=0xef => (2, 15, 0x80, 0xbf),
            0xf0 => (3, 7, 0x90, 0xbf),
            0xf4 if !GLIBC => (3, 7, 0x80, 0x8f),
            0xf1..=0xf4 => (3, 7, 0x80, 0xbf),
            0xf5..=0xf7 if GLIBC => (3, 7, 0x80, 0xbf),
            0xf8 if GLIBC => (4, 3, 0x88, 0xbf),
            0xf9..=0xfb if GLIBC => (4, 3, 0x80, 0xbf),
            0xfc if GLIBC => (5, 1, 0x84, 0xbf),
            0xfd if GLIBC => (5, 1, 0x80, 0xbf),
            _ => return Pending::NONE,
        };
        let cp = u32::from(b & bits);
        Pending { need, cp, lo, hi }
    }

    /// Takes the next byte. False when it cannot continue the scalar.
    #[inline(always)]
    fn take(&mut self, b: u8) -> bool {
        if b < self.lo || b > self.hi {
            return false;
        }
        *self = Pending {
            need: self.need - 1,
            cp: self.cp << 6 | u32::from(b & 0x3f),
            ..Pending::NONE
        };
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Counts {
    pub lines: u64,
    pub words: u64,
    pub chars: u64,
    pub bytes: u64,
    pub max_line: u64,
    in_word: bool,
    /// The width of the current line so far.
    column: u64,
    pending: Pending,
    enc: Encoding,
}

impl Counts {
    pub fn new(enc: Encoding) -> Counts {
        Counts {
            lines: 0,
            words: 0,
            chars: 0,
            bytes: 0,
            max_line: 0,
            in_word: false,
            column: 0,
            pending: Pending::NONE,
            enc,
        }
    }

    /// What the size of a file answers without reading it.
    pub fn from_size(len: u64, enc: Encoding) -> Counts {
        Counts {
            bytes: len,
            chars: if enc == Encoding::Single { len } else { 0 },
            ..Counts::new(enc)
        }
    }

    /// Adds the counts of another file, or of the part of the file behind a line end.
    pub fn add(&mut self, o: &Counts) {
        self.lines = self.lines.saturating_add(o.lines);
        self.words = self.words.saturating_add(o.words);
        self.bytes = self.bytes.saturating_add(o.bytes);
        self.chars = self.chars.saturating_add(o.chars);
        self.max_line = self.max_line.max(o.max_line);
    }

    /// The last line counts even without a newline, and an unfinished scalar is an error.
    pub fn finish(&mut self, w: Wants) {
        self.end_line();
        self.column = 0;
        self.end_pending(w);
    }

    /// How many bytes the unfinished scalar still needs.
    pub fn need(&self) -> u64 {
        self.pending.need.into()
    }

    #[inline(always)]
    fn end_line(&mut self) {
        self.max_line = self.max_line.max(self.column);
        self.column = 0;
    }

    #[inline(always)]
    fn widen(&mut self, n: u64) {
        self.column = self.column.saturating_add(n);
    }

    /// Something that is not white space.
    #[inline(always)]
    fn word(&mut self, w: Wants) {
        if w.words && !self.in_word {
            self.words = self.words.saturating_add(1);
            self.in_word = true;
        }
    }

    /// An unfinished scalar is one encoding error: no character, but part of a word.
    #[inline(always)]
    fn end_pending(&mut self, w: Wants) {
        if self.pending.need > 0 {
            self.pending = Pending::NONE;
            self.word(w);
        }
    }

    fn scalar(&mut self, cp: u32, w: Wants) {
        if w.chars {
            self.chars = self.chars.saturating_add(1);
        }
        if w.max_line {
            self.widen(char_width(cp));
        }
        if is_word_space(cp) {
            self.in_word &= !w.words;
        } else {
            self.word(w);
        }
    }

    /// Takes one byte. Newlines are only counted by `scan`.
    pub fn step(&mut self, b: u8, w: Wants) {
        if matches!(b, b'\n' | 12 | b'\r' | b'\t') {
            self.end_pending(w);
            if w.chars {
                self.chars = self.chars.saturating_add(1);
            }
            if w.max_line {
                if b == b'\t' {
                    self.widen(8 - (self.column & 7));
                } else {
                    self.end_line();
                }
            }
            self.in_word &= !w.words;
            return;
        }
        if self.enc == Encoding::Single {
            if w.chars {
                self.chars = self.chars.saturating_add(1);
            }
            if w.max_line && matches!(b, b' '..=b'~') {
                self.widen(1);
            }
            if matches!(b, b' ' | 11 | 0xa0) {
                self.in_word &= !w.words;
            } else {
                self.word(w);
            }
            return;
        }
        if self.pending.need > 0 {
            if self.pending.take(b) {
                if self.pending.need == 0 {
                    let cp = std::mem::replace(&mut self.pending, Pending::NONE).cp;
                    self.scalar(cp, w);
                }
                return;
            }
            // The byte is read again as the start of something.
            self.end_pending(w);
        }
        if b < 0x80 {
            return self.scalar(b.into(), w);
        }
        self.pending = Pending::open(b);
        if self.pending.need == 0 {
            self.word(w);
        }
    }

    /// Adds one chunk.
    pub fn scan(&mut self, d: &[u8], mut w: Wants) {
        self.bytes = self.bytes.saturating_add(d.len() as u64);
        if self.enc == Encoding::Single && w.chars {
            self.chars = self.chars.saturating_add(d.len() as u64);
            w.chars = false;
        }
        if !w.words && !w.chars && !w.max_line && !w.lines {
            return;
        }
        #[cfg(target_arch = "x86_64")]
        {
            if std::arch::is_x86_feature_detected!("avx2") {
                // SAFETY: the processor has the feature.
                unsafe { self.scan_avx2(d, w) }
            } else {
                self.steps(d, w);
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        self.scan_blocks(d, w);
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,popcnt,bmi1,bmi2")]
    fn scan_avx2(&mut self, d: &[u8], w: Wants) {
        self.scan_blocks(d, w);
    }

    #[inline(always)]
    fn scan_blocks(&mut self, d: &[u8], w: Wants) {
        match (w.max_line, w.words) {
            (true, _) => max_line::scan(self, d, w),
            (false, true) => words::scan(self, d, w),
            (false, false) if w.chars => words::scan_chars(self, d, w.lines),
            (false, false) => self.lines = self.lines.saturating_add(newlines(d)),
        }
    }

    /// Takes the bytes one by one, counting newlines too.
    fn steps(&mut self, d: &[u8], w: Wants) {
        for &b in d {
            if w.lines && b == b'\n' {
                self.lines = self.lines.saturating_add(1);
            }
            self.step(b, w);
        }
    }
}

/// Counts newlines in lanes, which are summed before they overflow.
#[inline(always)]
fn newlines(d: &[u8]) -> u64 {
    let (blocks, tail) = d.as_chunks::<64>();
    let mut total = tail.iter().filter(|b| **b == b'\n').count() as u64;
    for part in blocks.chunks(255) {
        let mut lanes = Block::splat(0);
        for b in part {
            lanes = lanes.add(Block::load(b).is(b'\n').and(Block::splat(1)));
        }
        total += lanes.sum();
    }
    total
}

/// ASCII white space, glibc's `iswspace` scalars, and the no-break spaces GNU `wc` adds: U+00A0,
/// U+2007, U+202F and U+2060.
#[inline(always)]
fn is_word_space(cp: u32) -> bool {
    matches!(
        cp,
        9..=13
            | 32
            | 0xa0
            | 0x1680
            | 0x2000..=0x200a
            | 0x2028
            | 0x2029
            | 0x202f
            | 0x205f
            | 0x2060
            | 0x3000
    )
}

/// Finds the first block that is not all ASCII.
#[inline(always)]
fn skip_ascii(d: &[u8], mut at: usize) -> usize {
    while d.len() - at >= 64 && !load(d, at).any_high() {
        at += 64;
    }
    while at < d.len() && d[at] < 0x80 {
        at += 1;
    }
    at
}

#[inline(always)]
fn printable(v: Block) -> Block {
    v.range(b' ', b'~')
}

/// `\n`, `\f` and `\r`.
#[inline(always)]
fn line_ends(v: Block) -> Block {
    v.is(b'\n').or(v.range(12, 13))
}

#[cfg(test)]
pub mod bwc_tests;
#[cfg(test)]
mod tests;
