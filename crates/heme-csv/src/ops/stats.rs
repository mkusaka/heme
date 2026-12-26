//! `stats`.
use super::filter::parse_f64;
use super::moments::Moments;
use super::plain::{crlf_only, target_field};
use heme_csv::simd::{U8x64, below};
use heme_csv::{FieldSink, FieldSpan, Options, PlainSink, QuotedSink, Quoting, Row};

/// Adds up one column.
#[derive(Clone, Copy)]
pub struct Stats {
    pub target: usize,
    quote: u8,
    col: usize,
    /// The value of the current record, which may still be rolled back.
    pending: f64,
    pub values: Moments,
}

impl Stats {
    pub fn new(target: usize, quote: u8) -> Stats {
        Stats {
            target,
            quote,
            col: 0,
            pending: f64::NAN,
            values: Moments::default(),
        }
    }

    #[inline(always)]
    pub fn add(&mut self, field: &[u8]) {
        let x = parse_f64(field);
        if !x.is_nan() {
            self.values.add(x);
        }
    }

    /// Takes whole lines without quotes and lone CRs, and returns how many. If
    /// there are any, it leaves no trace and returns `None`.
    pub fn add_plain(&mut self, data: &[u8], delim: u8) -> Option<usize> {
        let mut s = *self;
        let (end, col) = (data.len(), self.target);
        let (mut rows, mut first, mut start, mut at, mut base) = (0, 0, 0, 0, 0);
        let mut crlf = false;
        macro_rules! end_row {
            ($stop:expr) => {{
                let lf = $stop;
                let stop = lf - usize::from(crlf && lf > first && data[lf - 1] == b'\r');
                if first < stop && at == col {
                    s.add(&data[start..stop]);
                }
                rows += 1;
                first = lf + 1;
                start = first;
                at = 0;
            }};
        }
        while base + 64 <= end {
            let v = U8x64::load(data, base);
            let (quotes, cr) = (v.eq(self.quote), v.eq(b'\r'));
            let mut ends = v.eq(b'\n').bitmask();
            if (quotes | cr).any() {
                if quotes.any() || !crlf_only(data, base + 64, cr.bitmask(), ends) {
                    return None;
                }
                crlf = true;
            }
            let mut delims = v.eq(delim).bitmask();
            while ends != 0 {
                let bit = ends.trailing_zeros() as usize;
                ends &= ends - 1;
                let d = delims & below(bit);
                delims &= !below(bit);
                if let Some((lo, hi)) = target_field(base, d, col, &mut at, &mut start) {
                    s.add(&data[lo..hi]);
                }
                end_row!(base + bit);
            }
            if let Some((lo, hi)) = target_field(base, delims, col, &mut at, &mut start) {
                s.add(&data[lo..hi]);
            }
            base += 64;
        }
        while base < end {
            match data[base] {
                b if b == self.quote => return None,
                b'\r' if data.get(base + 1) != Some(&b'\n') => return None,
                b'\r' => crlf = true,
                b'\n' => end_row!(base),
                b if b == delim => {
                    if at == col {
                        s.add(&data[start..base]);
                    }
                    at += 1;
                    start = base + 1;
                }
                _ => {}
            }
            base += 1;
        }
        self.values = s.values;
        Some(rows)
    }
}

impl FieldSink for Stats {
    fn unescape(&self) -> bool {
        true
    }

    fn on_field(&mut self, field: &[u8], _o: &Options, _span: FieldSpan) {
        if self.col == self.target {
            self.add(field);
        }
        self.col += 1;
    }

    fn on_row(&mut self, _row: Row) {
        self.col = 0;
    }
}

impl PlainSink for Stats {
    fn accepts(&self) -> bool {
        true
    }

    #[inline]
    fn next_column(&self) -> Option<usize> {
        Some(self.target)
    }

    #[inline]
    fn on_plain_field(&mut self, field: &[u8]) {
        self.add(field);
    }

    fn on_plain_row(&mut self, _raw: &[u8], _row: Row) {}
}

impl QuotedSink for Stats {
    /// A doubled quote never is part of a number, unless the quote byte is.
    fn accepts_quoted(&self) -> bool {
        !matches!(self.quote, b'0'..=b'9' | b'.' | b'+' | b'-' | b'e' | b'E')
    }

    #[inline]
    fn next_quoted_col(&self) -> Option<usize> {
        Some(self.target)
    }

    #[inline]
    fn on_quoted_field(&mut self, field: &[u8], span: FieldSpan, _need_quotes: bool) {
        self.pending = if span.quoting == Quoting::Escaped {
            f64::NAN
        } else {
            parse_f64(field)
        };
    }

    #[inline]
    fn on_quoted_row(&mut self, _raw: &[u8], _has_quote: bool, _row: Row) {
        if !self.pending.is_nan() {
            self.values.add(self.pending);
            self.pending = f64::NAN;
        }
    }

    fn rollback_row(&mut self) {
        self.col = 0;
        self.pending = f64::NAN;
    }
}
