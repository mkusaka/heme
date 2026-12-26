//! Display widths (`count/width.blood`): the current line's column after a block, and the widths of
//! the scalars that start in it.
use crate::width_table::WIDTHS;
use heme_simd::U8x64;

/// What the current line and the longest one are, in columns.
#[derive(Clone, Copy)]
pub struct Line {
    pub column: u64,
    pub longest: u64,
}

fn bits(m: u64) -> u64 {
    m.count_ones().into()
}

/// The bits below `n`, for `n` up to 64.
#[inline(always)]
fn below(n: u32) -> u64 {
    if n >= 64 { u64::MAX } else { (1 << n) - 1 }
}

impl Line {
    #[inline(always)]
    fn end(&mut self) {
        self.longest = self.longest.max(self.column);
        self.column = 0;
    }

    #[inline(always)]
    fn widen(&mut self, n: u64) {
        self.column = self.column.saturating_add(n);
    }

    /// A block where every byte but the line ends takes one column.
    #[inline(always)]
    pub fn plain(&mut self, mut ends: u64) {
        let mut from = 0;
        while ends != 0 {
            let at = ends.trailing_zeros();
            self.widen((at - from).into());
            self.end();
            from = at + 1;
            ends &= ends - 1;
        }
        self.widen((64 - from).into());
    }

    /// A block without tabs. `one` marks what takes a column, and `two` what takes another one.
    #[inline(always)]
    pub fn block(&mut self, one: u64, two: u64, mut ends: u64) {
        let mut done = 0;
        while ends != 0 {
            let until = below(ends.trailing_zeros());
            let part = until & !done;
            self.widen(bits(one & part) + bits(two & part));
            self.end();
            done = until;
            ends &= ends - 1;
        }
        self.widen(bits(one & !done) + bits(two & !done));
    }

    /// A block with tabs, each of which goes to the next multiple of eight.
    #[inline(always)]
    pub fn tabs(&mut self, one: u64, two: u64, ends: u64, tabs: u64) {
        let mut done = 0;
        let mut stops = ends | tabs;
        while stops != 0 {
            let until = below(stops.trailing_zeros());
            let part = until & !done;
            self.widen(bits(one & part) + bits(two & part));
            if tabs & (until + 1) != 0 {
                self.widen(8 - (self.column & 7));
            } else {
                self.end();
            }
            done = until;
            stops &= stops - 1;
        }
        self.widen(bits(one & !done) + bits(two & !done));
    }

    /// The bytes `from..to` of a line, where all but the tabs take one column. Tabs that are at
    /// most 16 bytes apart are added up without a loop: behind the first one every gap takes one
    /// stop, or two when it is 8 bytes or longer.
    #[inline(always)]
    fn tabbed_part(&mut self, from: u32, to: u32, tabs: u64) {
        if tabs == 0 {
            return self.widen((to - from).into());
        }
        let first = tabs.trailing_zeros();
        self.widen((first - from).into());
        self.widen(8 - (self.column & 7));
        let mut rest = tabs & (tabs - 1);
        if rest == 0 {
            return self.widen((to - first - 1).into());
        }
        let reach = |m: u64, n: u32| m | m << n;
        let near = reach(reach(reach(tabs, 1), 2), 4);
        let far = rest & !(near << 1);
        if far & !(reach(near, 8) << 1) == 0 {
            self.widen((bits(rest) + bits(far)) * 8);
            let last = 63 - tabs.leading_zeros();
            return self.widen((to - last - 1).into());
        }
        let mut done = first + 1;
        while rest != 0 {
            let at = rest.trailing_zeros();
            self.widen((at - done).into());
            self.widen(8 - (self.column & 7));
            done = at + 1;
            rest &= rest - 1;
        }
        self.widen((to - done).into());
    }

    /// A block where every byte is a tab, a line end or takes one column.
    #[inline(always)]
    pub fn plain_tabs(&mut self, mut ends: u64, tabs: u64) {
        let mut from = 0;
        while ends != 0 {
            let at = ends.trailing_zeros();
            self.tabbed_part(from, at, tabs & below(at) & !below(from));
            self.end();
            from = at + 1;
            ends &= ends - 1;
        }
        if from < 64 {
            self.tabbed_part(from, 64, tabs & !below(from));
        }
    }

    /// An ASCII block with tabs or controls. `one` marks what is printable.
    #[inline(always)]
    pub fn ascii(&mut self, one: u64, ends: u64, tabs: u64) {
        if tabs == 0 {
            self.block(one, 0, ends);
        } else if one | ends | tabs == u64::MAX {
            self.plain_tabs(ends, tabs);
        } else {
            self.tabs(one, 0, ends, tabs);
        }
    }

    #[inline(always)]
    pub fn any(&mut self, one: u64, two: u64, ends: u64, tabs: u64) {
        if tabs == 0 {
            self.block(one, two, ends);
        } else {
            self.tabs(one, two, ends, tabs);
        }
    }
}

/// The columns of `cp` as glibc's `wcwidth` gives them, from the table of the pinned Blood version.
pub fn char_width(cp: u32) -> u64 {
    if cp < 0x80 {
        return u64::from((0x20..0x7F).contains(&cp));
    }
    if cp > 0x10FFFF {
        return 0;
    }
    let i = WIDTHS.partition_point(|r| r.1 < cp);
    match WIDTHS.get(i) {
        Some(&(first, _, w)) if first <= cp => u64::from(w),
        _ => 1,
    }
}

/// `char_width` for scalars outside ASCII that come in rising order from `i` on.
const fn next_width(cp: u32, i: &mut usize) -> u8 {
    while *i < WIDTHS.len() && WIDTHS[*i].1 < cp {
        *i += 1;
    }
    if *i < WIDTHS.len() && WIDTHS[*i].0 <= cp {
        WIDTHS[*i].2
    } else {
        1
    }
}

/// Widths by the bytes of a scalar, in two steps. The first bytes choose a row of 64 widths:
/// - `PAIRS + (b0 & 63) * 64 + (b1 & 63)` for scalars of two and three bytes,
/// - `EMOJI + (b2 & 63)` for `F0 9F`, which is U+1F000 to U+1FFFF.
///
/// A row holds 0, 1 or 3, so that bit 0 is the first column and bit 1 the second. Rows 0 to 2 are
/// the uniform ones.
const PAIRS: usize = 256 * 64;
pub const EMOJI: usize = PAIRS + 64 * 64;
pub static WIDTH_ROWS: [u8; EMOJI + 64] = width_rows();

const fn width_rows() -> [u8; EMOJI + 64] {
    const COLUMNS: [u8; 3] = [0, 1, 3];
    let mut out = [0; EMOJI + 64];
    let mut k = 0;
    while k < 64 {
        out[64 + k] = 1;
        out[128 + k] = 3;
        k += 1;
    }
    let mut rows = 3;
    let mut i = 0;
    // Two bytes: the width does not depend on a third one, so uniform rows do.
    let mut cp = 0x80;
    while cp < 0x800 {
        out[PAIRS + cp as usize] = next_width(cp, &mut i);
        cp += 1;
    }
    // Three bytes, then the emoji block.
    let mut base = 0x800;
    while base < 0x20000 {
        let slot = if base < 0x10000 {
            PAIRS + (0xe0 & 63) * 64 + (base >> 6) as usize
        } else if base >= 0x1f000 {
            EMOJI + (base >> 6 & 63) as usize
        } else {
            base += 64;
            continue;
        };
        let mut row = [0; 64];
        let mut uniform = true;
        let mut k = 0;
        while k < 64 {
            row[k] = next_width(base + k as u32, &mut i);
            uniform = uniform && row[k] == row[0];
            k += 1;
        }
        if uniform {
            out[slot] = row[0];
        } else {
            assert!(rows < 256);
            out[slot] = rows as u8;
            let mut k = 0;
            while k < 64 {
                out[rows * 64 + k] = COLUMNS[row[k] as usize];
                k += 1;
            }
            rows += 1;
        }
        base += 64;
    }
    out
}

/// The columns of the valid scalar whose bytes `w` holds, the first one lowest.
#[inline(always)]
pub fn columns(w: u32) -> u64 {
    let six = |n: u32| (w >> (8 * n) & 63) as usize;
    if w & 0xff < 0xf0 {
        let row = usize::from(WIDTH_ROWS[PAIRS + six(0) * 64 + six(1)]);
        return WIDTH_ROWS[row * 64 + six(2)].into();
    }
    if w & 0xffff == 0x9ff0 {
        let row = usize::from(WIDTH_ROWS[EMOJI + six(2)]);
        return WIDTH_ROWS[row * 64 + six(3)].into();
    }
    columns_beyond(w)
}

#[cold]
pub fn columns_beyond(w: u32) -> u64 {
    let part = |n: u32, bits: u32| w >> (8 * n) & bits;
    let cp = part(0, 7) << 18 | part(1, 63) << 12 | part(2, 63) << 6 | part(3, 63);
    [0, 1, 3][char_width(cp) as usize]
}

/// Sorts out the lead bytes after which every scalar has the same width. Returns the others.
#[inline(always)]
pub fn uniform_leads(v: U8x64, leads: u64, one: &mut u64, two: &mut u64) -> u64 {
    const HIGH: [u8; 16] = [
        0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0, 0, 0, 0, 0x21, 0x02, 0x14, 0x08,
    ];
    const LOW: [u8; 16] = [
        0x82, 0x8a, 0x88, 0x83, 0x9b, 0x93, 0x91, 0x91, 0x91, 0x91, 0x83, 0x91, 0xb0, 0x80, 0x85,
        0x81,
    ];
    let class = v.high_nibbles(U8x64::table(&HIGH)) & v.low_nibbles(U8x64::table(&LOW));
    *one |= leads & !class.has(0x20).bitmask();
    *two |= class.has(0x10).bitmask() & leads;
    leads & class.eq(0).bitmask()
}

/// Six tables for the nibbles of the first three bytes of a scalar. Their entries share a bit if
/// the scalar is in the class of that bit.
struct Classes([[u8; 16]; 6]);

/// One column in bits 0 to 5 (Latin-1 punctuation, Cyrillic, Hebrew, Syriac, Devanagari, general
/// punctuation), none in bits 6 and 7 (Devanagari marks, format characters).
const NARROW: Classes = Classes([
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x0e, 0xf0, 0],
    [0x50, 0, 0xa7, 0, 0, 0, 0, 6, 2, 8, 0, 0, 0, 6, 4, 4],
    [0, 0, 0, 0, 0, 0, 0, 0, 0xa8, 0x04, 0x53, 0x03, 0, 0, 0, 0],
    [
        0xaf, 0x2f, 0x2f, 0x0f, 0x3f, 0x6f, 0x2f, 0x2f, 0x2f, 0x2f, 0x2f, 0x27, 0x07, 0x27, 0x27,
        0x07,
    ],
    [
        0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0x0f, 0xcf, 0x3f, 0x9f, 0x3f, 0x0f, 0x0f, 0x0f,
        0x0f,
    ],
    [
        0x3f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x7f, 0x3f, 0x2f, 0xbf, 0xaf, 0xff, 0xbf,
        0x3f,
    ],
]);
/// Two columns: kana, CJK punctuation, Hangul and fullwidth forms.
const WIDE: Classes = Classes([
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0],
    [0, 0, 0, 0x9f, 0, 0, 0, 0, 0, 0, 0x80, 0, 0, 0x40, 0, 0x20],
    [0, 0, 0, 0, 0, 0, 0, 0, 0x5f, 0x40, 0, 0xa0, 0, 0, 0, 0],
    [
        0xc5, 0xce, 0xd3, 0xc7, 0xc0, 0xc7, 0xc0, 0xc0, 0xc0, 0xc7, 0xc7, 0xc7, 0xe7, 0xc7, 0x87,
        0x87,
    ],
    [0, 0, 0, 0, 0, 0, 0, 0, 0xc9, 0xf4, 0xe2, 0xe2, 0, 0, 0, 0],
    [
        0xf7, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xef, 0xef, 0xef, 0xef, 0xff, 0xff, 0xff, 0xff,
        0xff,
    ],
]);
/// One column in bits 0 to 4 (spaces, symbols), two in bits 5 and 6 (emoji, fullwidth
/// punctuation), none in bit 7 (variation selectors).
const MIXED: Classes = Classes([
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xdf, 0x20],
    [0x30, 0, 0x0f, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xc0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x2e, 0x10, 0xc0, 0, 0, 0, 0],
    [
        0x07, 0x06, 0x06, 0x06, 0x16, 0x06, 0x06, 0, 0x8e, 0, 0, 0, 0x40, 0x44, 0, 0x26,
    ],
    [0, 0, 0, 0, 0, 0, 0, 0, 0xd3, 0x28, 0x07, 0x06, 0, 0, 0, 0],
    [
        0x8f, 0xcf, 0xef, 0xdf, 0xd7, 0xd7, 0xdf, 0xdf, 0xfe, 0xde, 0xfe, 0xde, 0xde, 0xde, 0xde,
        0xde,
    ],
]);

impl Classes {
    #[inline(always)]
    fn of(&self, b: [U8x64; 3]) -> U8x64 {
        let [t0, t1, t2, t3, t4, t5] = self.0.each_ref().map(U8x64::table);
        let first = b[0].high_nibbles(t0) & b[0].low_nibbles(t1);
        let second = b[1].high_nibbles(t2) & b[1].low_nibbles(t3);
        first & second & b[2].high_nibbles(t4) & b[2].low_nibbles(t5)
    }
}

/// Adds the widths of the valid scalars whose lead bytes `hard` marks in the block at `at`. Reads
/// 3 bytes past the block, and does nothing when they are missing.
// Its tables need all registers of x86-64, and few blocks get here.
#[cfg_attr(not(target_arch = "x86_64"), inline(always))]
#[cfg_attr(target_arch = "x86_64", inline(never))]
pub fn other_leads(d: &[u8], at: usize, hard: u64, one: &mut u64, two: &mut u64) {
    if hard == 0 || d.len().saturating_sub(at) < 67 {
        return;
    }
    *one &= !hard;
    *two &= !hard;
    let word = |i: u32| {
        let at = at + i as usize;
        u32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes"))
    };
    let few = |m: u64| {
        let m = m & (m - 1);
        m & m.wrapping_sub(1) == 0
    };
    let mut rest = hard;
    if !few(rest) {
        let b = [0, 1, 2].map(|i| U8x64::load(d, at + i));
        let wide = !WIDE.of(b).eq(0).bitmask() & rest;
        *one |= wide;
        *two |= wide;
        rest &= !wide;
        if rest != 0 && !few(rest) {
            let (narrow, mixed) = (NARROW.of(b), MIXED.of(b));
            let known = !(narrow | mixed).eq(0).bitmask() & rest;
            let none = (narrow.has(0xc0) | mixed.high()).bitmask();
            *one |= known & !none;
            *two |= mixed.has(0x60).bitmask() & known;
            rest &= !known;
        }
    }
    while rest != 0 {
        let i = rest.trailing_zeros();
        rest &= rest - 1;
        let c = columns(word(i));
        *one |= (c & 1) << i;
        *two |= (c >> 1) << i;
    }
}
