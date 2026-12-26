//! Whole-buffer passes.
use crate::count::{PlainKind, plain_kind};
use crate::cursor::fields_of;
use crate::escape::{Unescape, emit_clamped};
use crate::grammar::skip_cr;
use crate::mode::{ALL, BATCH, Block, Plan, batch_full};
use crate::scan::{crlf_mask, row_ends, scan_direct};
use crate::simd::{U8x64, below};
use crate::types::{Error, FieldSink, FieldSpan, Options, Result, Row, RowSink, ScanStats};

/// A pass over text without quotes and with bounded records. `CR` says that
/// there may be CRs. `line` is the line of the first record, 0 if not tracked.
pub(crate) fn scan_plain<S: FieldSink, const CR: bool>(
    data: &[u8],
    o: &Options,
    line: usize,
    sink: &mut S,
) -> ScanStats {
    let n = data.len();
    let step = usize::from(line != 0);
    let mut stats = ScanStats {
        rows: 0,
        fields: 0,
        line,
    };
    let (mut field, mut fields, mut base, mut prev_cr) = (0, 0, 0, 0);
    macro_rules! emit {
        ($stop:expr) => {{
            fields += 1;
            emit_clamped(sink, data, o, FieldSpan::plain(field, $stop));
        }};
    }
    macro_rules! end_row {
        ($next:expr) => {{
            stats.rows += 1;
            stats.fields += fields;
            stats.line += step;
            field = $next;
            sink.on_row(Row {
                next: field,
                fields,
                line: stats.line,
            });
            fields = 0;
        }};
    }
    while base + 64 <= n {
        let v = U8x64::load(data, base);
        let (mut delims, lf) = (v.eq(o.delimiter).bitmask(), v.eq(b'\n').bitmask());
        let cr = if CR { v.eq(b'\r').bitmask() } else { 0 };
        let mut ends = if CR { row_ends(lf, cr, prev_cr) } else { lf };
        let crlf = if CR { crlf_mask(data, base, lf, cr) } else { 0 };
        while ends != 0 {
            let bit = ends.trailing_zeros() as usize;
            ends &= ends - 1;
            let mut d = delims & below(bit);
            delims &= !below(bit);
            while d != 0 {
                let stop = base + d.trailing_zeros() as usize;
                d &= d - 1;
                emit!(stop);
                field = stop + 1;
            }
            let stop = base + bit;
            if fields != 0 || stop != field {
                emit!(stop);
            }
            end_row!(stop + 1 + (crlf >> bit & 1) as usize);
        }
        while delims != 0 {
            let stop = base + delims.trailing_zeros() as usize;
            delims &= delims - 1;
            emit!(stop);
            field = stop + 1;
        }
        prev_cr = cr >> 63;
        base += 64;
    }
    if CR && prev_cr != 0 && data.get(base) == Some(&b'\n') {
        base += 1;
    }
    while base < n {
        let b = data[base];
        if b == o.delimiter {
            emit!(base);
            field = base + 1;
        } else if b == b'\n' || CR && b == b'\r' {
            if fields != 0 || base != field {
                emit!(base);
            }
            let next = if b == b'\r' {
                skip_cr(data, base)
            } else {
                base + 1
            };
            end_row!(next);
            base = next;
            continue;
        }
        base += 1;
    }
    if fields != 0 || n != field {
        emit!(n);
        sink.on_row(Row {
            next: n,
            fields,
            line: stats.line,
        });
        stats.rows += 1;
        stats.fields += fields;
    }
    stats
}

/// Passes every record of `data` to `sink`.
pub fn scan_all<S: FieldSink>(data: &[u8], o: &Options, sink: &mut S) -> Result<ScanStats> {
    let line = usize::from(o.track_lines);
    match plain_kind(data, o) {
        PlainKind::Lf => return Ok(scan_plain::<S, false>(data, o, line, sink)),
        PlainKind::Cr => return Ok(scan_plain::<S, true>(data, o, line, sink)),
        PlainKind::No => {}
    }
    let mut un = Unescape::default();
    let res = scan_direct::<S, ALL>(data, sink, &mut Plan::new(1, 0), o, &mut un)?;
    Ok(ScanStats {
        rows: res.rows,
        fields: res.fields,
        line: res.line,
    })
}

/// [`scan_all`] with an owned sink.
pub fn fold_all<S: FieldSink>(data: &[u8], o: &Options, mut sink: S) -> Result<(ScanStats, S)> {
    let stats = scan_all(data, o, &mut sink)?;
    Ok((stats, sink))
}

/// Up to 64 records and their fields. More than 256 fields move to `spill`.
struct Batch {
    rows: [Row; BATCH],
    row_ends: [usize; BATCH],
    n: usize,
    spans: [FieldSpan; 256],
    len: usize,
    spilled: bool,
    spill: Vec<FieldSpan>,
}

impl Batch {
    fn new() -> Batch {
        Batch {
            rows: [Row::default(); BATCH],
            row_ends: [0; BATCH],
            n: 0,
            spans: [FieldSpan::EMPTY; 256],
            len: 0,
            spilled: false,
            spill: vec![],
        }
    }

    fn clear(&mut self) {
        (self.n, self.len, self.spilled) = (0, 0, false);
        self.spill.clear();
    }

    #[cold]
    fn spill_push(&mut self, span: FieldSpan) {
        if !self.spilled {
            self.spilled = true;
            self.spill.reserve(512);
            self.spill.extend_from_slice(&self.spans[..self.len]);
        }
        self.spill.push(span);
        self.len = self.spill.len();
    }

    #[inline(always)]
    fn push(&mut self, span: FieldSpan) {
        if !self.spilled && self.len < 256 {
            self.spans[self.len] = span;
            self.len += 1;
        } else {
            self.spill_push(span);
        }
    }

    /// Visits the records with their fields.
    #[inline]
    fn visit<E>(
        &self,
        visit: &mut impl FnMut(Row, &[FieldSpan]) -> std::result::Result<(), E>,
    ) -> std::result::Result<(), E> {
        let spans = if self.spilled {
            &self.spill[..]
        } else {
            &self.spans
        };
        let mut from = 0;
        for (row, end) in self.rows[..self.n].iter().zip(&self.row_ends) {
            visit(*row, &spans[from..*end])?;
            from = *end;
        }
        Ok(())
    }
}

impl FieldSink for Batch {
    #[inline(always)]
    fn unescape(&self) -> bool {
        false
    }

    #[inline(always)]
    fn on_field(&mut self, _field: &[u8], _opts: &Options, span: FieldSpan) {
        self.push(span);
    }

    #[inline(always)]
    fn on_row(&mut self, row: Row) {
        if self.n < BATCH {
            self.rows[self.n] = row;
            self.row_ends[self.n] = self.len;
            self.n += 1;
        }
    }
}

/// Reads batch after batch.
struct Batches<'a> {
    data: &'a [u8],
    o: &'a Options,
    plain: bool,
    plan: Plan,
    un: Unescape,
    batch: Batch,
    stats: ScanStats,
}

impl<'a> Batches<'a> {
    fn new(data: &'a [u8], o: &'a Options) -> Batches<'a> {
        Batches {
            data,
            o,
            plain: plain_kind(data, o) == PlainKind::Lf,
            plan: Plan::new(1, 0),
            un: Unescape::default(),
            batch: Batch::new(),
            stats: ScanStats {
                line: usize::from(o.track_lines),
                ..ScanStats::default()
            },
        }
    }

    /// False at the end of the input.
    fn next(&mut self) -> Result<bool> {
        if self.plan.start >= self.data.len() {
            return Ok(false);
        }
        self.batch.clear();
        if self.plain && self.data.len() - self.plan.start >= 64 {
            self.next_plain();
            return Ok(true);
        }
        let batch = &mut self.batch;
        let res = scan_direct::<_, BATCH>(self.data, batch, &mut self.plan, self.o, &mut self.un)?;
        (self.plan.start, self.plan.line) = (res.consumed, res.line);
        self.stats.rows += res.rows;
        self.stats.fields += res.fields;
        self.stats.line = res.line;
        Ok(true)
    }

    /// Lines without quotes and CRs.
    fn next_plain(&mut self) {
        let (data, batch) = (self.data, &mut self.batch);
        let n = data.len();
        let step = usize::from(self.o.track_lines);
        let start = self.plan.start;
        let mut cached = self.plan.block.take();
        let mut base = cached.map_or(start, |b| b.base);
        let (mut live, mut field) = (u64::MAX << (start - base), start);
        let (mut line, mut rows, mut total) = (self.plan.line * step, 0, 0);
        let mut fields = 0;
        macro_rules! end_row {
            ($stop:expr) => {{
                if fields != 0 || $stop != field {
                    fields += 1;
                    batch.push(FieldSpan::plain(field, $stop));
                }
                field = $stop + 1;
                line += step;
                batch.on_row(Row {
                    next: field,
                    fields,
                    line,
                });
                rows += 1;
                total += fields;
                fields = 0;
            }};
        }
        let mut full = false;
        'blocks: while base + 64 <= n {
            let block = cached.take().unwrap_or_else(|| {
                let v = U8x64::load(data, base);
                Block {
                    base,
                    delim: v.eq(self.o.delimiter).bitmask(),
                    lf: v.eq(b'\n').bitmask(),
                    ..Block::default()
                }
            });
            let (mut delims, mut ends) = (block.delim & live, block.lf & live);
            live = u64::MAX;
            while ends != 0 {
                let bit = ends.trailing_zeros() as usize;
                ends &= ends - 1;
                let d = delims & below(bit);
                delims &= !below(bit);
                fields += d.count_ones() as usize;
                fields_of(base, d, &mut field, |a, b| {
                    batch.push(FieldSpan::plain(a, b))
                });
                end_row!(base + bit);
                if batch_full(BATCH, rows, total) {
                    self.plan.cache(block, field);
                    full = true;
                    break 'blocks;
                }
            }
            fields += delims.count_ones() as usize;
            fields_of(base, delims, &mut field, |a, b| {
                batch.push(FieldSpan::plain(a, b))
            });
            base += 64;
        }
        while !full && base < n {
            if data[base] == self.o.delimiter {
                batch.push(FieldSpan::plain(field, base));
                fields += 1;
                field = base + 1;
            } else if data[base] == b'\n' {
                end_row!(base);
                full = batch_full(BATCH, rows, total);
            }
            base += 1;
        }
        if !full && (fields != 0 || n != field) {
            batch.push(FieldSpan::plain(field, n));
            fields += 1;
            batch.on_row(Row {
                next: n,
                fields,
                line,
            });
            rows += 1;
            total += fields;
        }
        self.plan.start = if full { field } else { n };
        (self.plan.line, self.stats.line) = (line, line);
        self.stats.rows += rows;
        self.stats.fields += total;
    }
}

/// Visits every record with all of its fields. The first error of `visit` ends
/// the pass.
pub fn for_each_row<E: From<Error>>(
    data: &[u8],
    o: &Options,
    mut visit: impl FnMut(Row, &[FieldSpan]) -> std::result::Result<(), E>,
) -> std::result::Result<(), E> {
    let mut batches = Batches::new(data, o);
    while batches.next()? {
        batches.batch.visit(&mut visit)?;
    }
    Ok(())
}

/// Passes every record with all of its fields to `sink`.
pub fn scan_rows<R: RowSink>(data: &[u8], o: &Options, sink: &mut R) -> Result<ScanStats> {
    let mut batches = Batches::new(data, o);
    while batches.next()? {
        batches.batch.visit::<Error>(&mut |row, fields| {
            sink.on_row(data, o, row, fields);
            Ok(())
        })?;
    }
    Ok(batches.stats)
}

/// [`scan_rows`] with an owned sink.
pub fn fold_rows<R: RowSink>(data: &[u8], o: &Options, mut sink: R) -> Result<(ScanStats, R)> {
    let stats = scan_rows(data, o, &mut sink)?;
    Ok((stats, sink))
}
