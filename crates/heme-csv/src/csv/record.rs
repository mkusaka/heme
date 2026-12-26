//! A record that owns its bytes.
use crate::cursor::{Plain, fields_of};
use crate::escape::unescape_to_slice;
use crate::types::{FieldSpan, Options, Quoting};

/// The decoded fields of one record in one reused buffer: a copy of the raw
/// record, and behind it the fields that had doubled quotes.
#[derive(Default)]
pub struct OwnedRecord {
    buf: Vec<u8>,
    /// Bounds of each field in `buf`.
    bounds: Vec<(usize, usize)>,
    raw_len: usize,
    total: usize,
    /// The dialect, if the raw record needs no quotes in it.
    pub(crate) clean: Option<(u8, u8)>,
    pub(crate) spans: Vec<FieldSpan>,
}

impl OwnedRecord {
    pub fn new() -> OwnedRecord {
        OwnedRecord::default()
    }

    /// Reserves room for a record of about `bytes`.
    pub fn with_capacity(bytes: usize) -> OwnedRecord {
        OwnedRecord {
            buf: vec![0; bytes.max(64) + 64],
            bounds: Vec::with_capacity(64),
            ..OwnedRecord::default()
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.bounds.len()
    }

    /// Whether there is no field at all, as in a blank line.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.bounds.is_empty()
    }

    /// The length of all decoded fields together.
    #[inline]
    pub fn byte_len(&self) -> usize {
        self.total
    }

    /// The record as it was in the input, without the outermost quotes and the
    /// line break.
    #[inline]
    pub fn raw(&self) -> &[u8] {
        &self.buf[..self.raw_len]
    }

    /// Field `i`, or nothing behind the last one.
    #[inline]
    pub fn field(&self, i: usize) -> &[u8] {
        self.bounds
            .get(i)
            .map_or(&[], |(lo, hi)| &self.buf[*lo..*hi])
    }

    /// Drops the fields but keeps the memory.
    #[inline]
    pub fn clear(&mut self) {
        self.bounds.clear();
        (self.raw_len, self.total, self.clean) = (0, 0, None);
    }

    pub(crate) fn bounds(&self) -> &[(usize, usize)] {
        &self.bounds
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.buf
    }

    /// Copies `data[lo..lo + need]`: whole blocks when they are in reach.
    #[inline]
    fn copy_raw(&mut self, data: &[u8], lo: usize, need: usize) {
        if self.buf.len() < need + 128 {
            self.buf.resize((need + 128).max(2 * self.buf.len()), 0);
        }
        let from = &data[lo..];
        let blocks = if need <= 64 { 64 } else { 128 };
        if need <= 128 && from.len() >= blocks {
            self.buf[..blocks].copy_from_slice(&from[..blocks]);
        } else {
            self.buf[..need].copy_from_slice(&from[..need]);
        }
        self.raw_len = need;
    }

    pub(crate) fn fill(&mut self, data: &[u8], fields: &[FieldSpan], quote: u8) {
        self.clear();
        let (Some(first), Some(last)) = (fields.first(), fields.last()) else {
            return;
        };
        let lo = first.start - usize::from(first.quoting != Quoting::Plain && first.start > 0);
        let hi = last.end + usize::from(last.quoting != Quoting::Plain && last.end < data.len());
        self.copy_raw(data, lo, hi.saturating_sub(lo));
        let mut tail = self.raw_len;
        for f in fields {
            let (start, end) = if f.quoting == Quoting::Escaped && f.start < f.end {
                // Decoded fields go behind the raw copy.
                let raw = &data[f.start..f.end];
                let need = tail + raw.len() + 64;
                if self.buf.len() < need {
                    self.buf.resize(need.max(2 * self.buf.len()), 0);
                }
                let n = unescape_to_slice(raw, quote, &mut self.buf[tail..]);
                tail += n;
                (tail - n, tail)
            } else {
                (f.start - lo, f.end - lo)
            };
            self.bounds.push((start, end));
            self.total += end - start;
        }
    }

    /// `fill` for a record without quotes. Returns the number of fields.
    #[inline]
    pub(crate) fn fill_plain(&mut self, data: &[u8], p: &Plain, o: &Options) -> usize {
        self.clear();
        let need = p.stop - p.start;
        self.copy_raw(data, p.start, need);
        let mut field = p.start;
        for (base, mask) in p.bases.into_iter().zip(p.delims) {
            fields_of(base, mask, &mut field, |start, end| {
                self.bounds.push((start - p.start, end - p.start));
            });
        }
        let delims = self.bounds.len();
        if need != 0 {
            self.bounds.push((field - p.start, need));
        }
        self.total = need - delims;
        self.clean = Some((o.delimiter, o.quote));
        self.bounds.len()
    }
}
