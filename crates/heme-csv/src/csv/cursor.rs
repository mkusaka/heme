//! Reading one record at a time.
use crate::count::{PlainKind, plain_kind};
use crate::escape::Unescape;
use crate::grammar::{is_bad_opts, line_at};
use crate::mode::{Block, ONE, Origin, Plan};
use crate::record::OwnedRecord;
use crate::scan::scan_direct;
use crate::simd::{U8x64, below};
use crate::types::{FieldSink, FieldSpan, Options, Result, Row, find3};

/// The cached block belongs to one position and dialect.
#[derive(Clone, Copy)]
struct Cache {
    block: Block,
    at: usize,
    delim: u8,
    quote: u8,
}

/// A position in a buffer. It remembers the block it stopped in, so that short
/// records do not load it again. Any change of position, dialect or buffer
/// length drops the block.
#[derive(Default)]
pub struct Cursor {
    pub at: usize,
    /// The 1-based line at `at`; 0 when lines are not tracked.
    pub line: usize,
    /// The last place with a known line.
    anchor: Origin,
    cache: Option<Cache>,
    un: Unescape,
}

/// A record without quotes and CRs, found in at most two blocks or, when
/// `rest` is set, partly beyond them.
pub(crate) struct Plain {
    pub start: usize,
    pub stop: usize,
    /// Delimiters in the blocks at `bases`.
    pub delims: [u64; 2],
    pub bases: [usize; 2],
    last: Block,
    rest: bool,
}

/// Calls `f` with the bounds of each field that ends at a delimiter in `mask`.
#[inline(always)]
pub(crate) fn fields_of(
    base: usize,
    mut mask: u64,
    field: &mut usize,
    mut f: impl FnMut(usize, usize),
) {
    while mask != 0 {
        let stop = base + mask.trailing_zeros() as usize;
        mask &= mask - 1;
        f(*field, stop);
        *field = stop + 1;
    }
}

impl Cursor {
    #[inline]
    pub fn new(at: usize, line: usize) -> Cursor {
        Cursor {
            at,
            line,
            anchor: Origin { at, line },
            ..Cursor::default()
        }
    }

    #[inline(always)]
    pub(crate) fn reset(&mut self, at: usize, line: usize) {
        (self.at, self.line) = (at, line);
        self.anchor = Origin { at, line };
        self.cache = None;
    }

    #[inline(always)]
    fn save(&mut self, at: usize, line: usize, block: Option<Block>, o: &Options) {
        (self.at, self.line) = (at, line);
        self.cache = block.map(|block| Cache {
            block,
            at,
            delim: o.delimiter,
            quote: o.quote,
        });
    }

    #[inline(always)]
    fn cached(&self, len: usize, o: &Options) -> Option<Block> {
        let c = self.cache?;
        let same = c.at == self.at && c.delim == o.delimiter && c.quote == o.quote;
        (same && c.block.base + 64 <= len).then_some(c.block)
    }

    /// Finds the end of a plain record. `long` allows more than two blocks.
    #[inline(always)]
    pub(crate) fn plain_row(
        &self,
        data: &[u8],
        o: &Options,
        track: bool,
        long: bool,
    ) -> Option<Plain> {
        let at = self.at;
        if is_bad_opts(data.len(), o) || at + 64 > data.len() || self.line == 0 && track {
            return None;
        }
        let load = |base: usize| {
            let v = U8x64::load(data, base);
            let odd = v.eq(o.quote) | v.eq(b'\r');
            (!odd.any()).then(|| Block {
                base,
                delim: v.eq(o.delimiter).bitmask(),
                lf: v.eq(b'\n').bitmask(),
                ..Block::default()
            })
        };
        let first = match self.cached(data.len(), o) {
            Some(b) if b.quote | b.cr != 0 => return None,
            Some(b) => b,
            None => load(at)?,
        };
        let live = u64::MAX << (at - first.base);
        let mut found = Plain {
            start: at,
            stop: 0,
            delims: [first.delim & live, 0],
            bases: [first.base, first.base + 64],
            last: first,
            rest: false,
        };
        let lf = first.lf & live;
        if lf != 0 {
            let bit = lf.trailing_zeros() as usize;
            found.delims[0] &= below(bit);
            found.stop = first.base + bit;
            return Some(found);
        }
        let second = first.base + 64;
        let limit = o.max_field_bytes.min(o.max_fields_per_row - 1);
        let mut from = second;
        if second + 64 <= data.len() && limit >= 128 {
            let b = load(second)?;
            found.delims[1] = b.delim;
            if b.lf != 0 {
                let bit = b.lf.trailing_zeros() as usize;
                found.delims[1] &= below(bit);
                found.stop = second + bit;
                found.last = b;
                return Some(found);
            }
            from = second + 64;
        }
        if !long {
            return None;
        }
        let cap = if data.len() - at > limit {
            at + limit
        } else {
            data.len()
        };
        if from >= cap {
            return None;
        }
        found.stop = find3(data, from, cap, b'\n', o.quote, b'\r');
        found.bases[1] = from - 64;
        found.rest = true;
        (found.stop < cap && data[found.stop] == b'\n').then_some(found)
    }

    /// Moves behind a plain record.
    #[inline(always)]
    pub(crate) fn finish_plain(
        &mut self,
        p: &Plain,
        fields: usize,
        track: bool,
        o: &Options,
    ) -> Row {
        let next = p.stop + 1;
        let line = if track { self.line + 1 } else { 0 };
        if self.line != 0 {
            self.anchor = Origin {
                at: self.at,
                line: self.line,
            };
        }
        let keep = !p.rest && next - p.last.base < 64;
        self.save(next, line, keep.then_some(p.last), o);
        Row { next, fields, line }
    }

    #[inline]
    pub(crate) fn try_plain_row<S: FieldSink>(
        &mut self,
        data: &[u8],
        o: &Options,
        track: bool,
        sink: &mut S,
    ) -> Option<Row> {
        let p = self.plain_row(data, o, track, true)?;
        let (mut field, mut fields) = (p.start, 0);
        let mut emit = |start: usize, end: usize| {
            fields += 1;
            sink.on_field(&data[start..end], o, FieldSpan::plain(start, end));
        };
        for (base, mask) in p.bases.into_iter().zip(p.delims) {
            fields_of(base, mask, &mut field, &mut emit);
        }
        if p.rest {
            // The delimiters behind the blocks above.
            let mut at = p.bases[1] + 64;
            while at < p.stop {
                let end = p.stop.min(at + 64);
                let mask = if at + 64 <= data.len() {
                    U8x64::load(data, at).eq(o.delimiter).bitmask() & below(end - at)
                } else {
                    let tail = data[at..end].iter().enumerate();
                    tail.fold(0, |m, (i, b)| m | u64::from(*b == o.delimiter) << i)
                };
                fields_of(at, mask, &mut field, &mut emit);
                at = end;
            }
        }
        if field != p.start || p.stop != field {
            emit(field, p.stop);
        }
        let row = self.finish_plain(&p, fields, track, o);
        sink.on_row(row);
        Some(row)
    }

    /// Passes the record at `at` to `sink`; `None` at the end. An error leaves
    /// the cursor where it is.
    pub fn scan_row<S: FieldSink>(
        &mut self,
        data: &[u8],
        o: &Options,
        sink: &mut S,
    ) -> Result<Option<Row>> {
        let at = self.at;
        if at >= data.len() {
            return Ok(None);
        }
        if data[at] != o.quote
            && let Some(row) = self.try_plain_row(data, o, o.track_lines, sink)
        {
            return Ok(Some(row));
        }
        let line = self.line;
        let origin = if line == 0 {
            self.anchor
        } else {
            Origin { at, line }
        };
        let start_line = if line == 0 && o.track_lines {
            line_at(data, origin.at, origin.line, at)
        } else {
            line
        };
        let mut plan = Plan {
            start: at,
            line: start_line,
            origin,
            base_offset: 0,
            block: self.cached(data.len(), o).filter(|_| at + 64 <= data.len()),
        };
        let res = scan_direct::<S, ONE>(data, sink, &mut plan, o, &mut self.un)?;
        self.anchor = origin;
        self.save(res.consumed, res.line, plan.block, o);
        Ok(Some(Row {
            next: res.consumed,
            fields: res.fields,
            line: res.line,
        }))
    }

    /// Reads the next record into `spans`, which an error leaves empty.
    pub fn next_row(
        &mut self,
        data: &[u8],
        o: &Options,
        spans: &mut Vec<FieldSpan>,
    ) -> Result<Option<Row>> {
        spans.clear();
        self.scan_row(data, o, spans).inspect_err(|_| spans.clear())
    }

    /// Reads the next record into a record of its own.
    pub fn next_record(
        &mut self,
        data: &[u8],
        o: &Options,
        rec: &mut OwnedRecord,
    ) -> Result<Option<Row>> {
        if self.at >= data.len() {
            return Ok(None);
        }
        if data[self.at] != o.quote
            && let Some(p) = self.plain_row(data, o, o.track_lines, false)
        {
            let fields = rec.fill_plain(data, &p, o);
            return Ok(Some(self.finish_plain(&p, fields, o.track_lines, o)));
        }
        let mut spans = std::mem::take(&mut rec.spans);
        let row = self.next_row(data, o, &mut spans);
        if let Ok(Some(_)) = row {
            rec.fill(data, &spans, o.quote);
        }
        rec.spans = spans;
        row
    }
}

/// Reads one record at `at` into `spans`; `None` at the end.
pub fn parse_row(
    data: &[u8],
    at: usize,
    o: &Options,
    line: usize,
    spans: &mut Vec<FieldSpan>,
) -> Result<Option<Row>> {
    Cursor::new(at, line).next_row(data, o, spans)
}

/// Reads one record at `at`; `None` at the end.
pub fn parse_record(
    data: &[u8],
    at: usize,
    o: &Options,
    line: usize,
    rec: &mut OwnedRecord,
) -> Result<Option<Row>> {
    Cursor::new(at, line).next_record(data, o, rec)
}

/// Visits every record as one reused [`OwnedRecord`].
pub fn for_each_record<E: From<crate::Error>>(
    data: &[u8],
    o: &Options,
    mut visit: impl FnMut(Row, &OwnedRecord) -> std::result::Result<(), E>,
) -> std::result::Result<(), E> {
    let mut rec = OwnedRecord::default();
    if plain_kind(data, o) == PlainKind::Lf {
        let mut cur = Cursor::new(0, 1);
        while let Some(row) = cur.next_record(data, o, &mut rec)? {
            visit(row, &rec)?;
        }
        return Ok(());
    }
    crate::rows::for_each_row(data, o, |row, fields| {
        rec.fill(data, fields, o.quote);
        visit(row, &rec)
    })
}
