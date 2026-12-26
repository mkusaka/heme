//! Reading from chunks of any size, with one incomplete record in memory.
use crate::count::{
    PlainKind, bounded_end, count_only, count_rows_prefix, is_plain, last_line, plain_prefix,
};
use crate::cursor::Cursor;
use crate::escape::Unescape;
use crate::grammar::{RecordState, can_probe, finish_row, probe_record, row_is_complete, skip_cr};
use crate::mode::{Pending, Plan, Prefix, StreamState, flush};
use crate::project::{PlainSink, QuotedSink, visit_plain, visit_quoted};
use crate::record::OwnedRecord;
use crate::rows::scan_plain;
use crate::scan::scan_stream;
use crate::types::{
    FieldSink, FieldSpan, NoopSink, Options, Problem, Result, Row, ScanStats, find, find2, find3,
};

/// What a pull from a [`StreamReader`] found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StreamStep {
    /// Spans index [`StreamReader::buffer`] until the next feed.
    Row(Row),
    NeedMore,
    Eof,
}

/// Consumed bytes are dropped once there are this many, and at least as many
/// as unread ones, so that moving the rest stays linear.
const COMPACT_MIN: usize = 4096;

/// A parser for input that arrives in chunks. Complete records are read from
/// the chunk itself; only an incomplete one is copied.
pub struct StreamReader {
    o: Options,
    buf: Vec<u8>,
    cur: Cursor,
    base_offset: usize,
    eof: bool,
    in_comment: bool,
    /// The grammar's state for the incomplete record, up to `probe_at`.
    probe: RecordState,
    probing: bool,
    probe_at: usize,
    /// How much of the buffer is known to have no quotes and line breaks.
    plain_checked: usize,
    plain_dirty: bool,
    state: StreamState,
    un: Unescape,
}

/// Whether to deliver fields or only count records.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Delivery {
    Fields,
    Count,
}

impl StreamReader {
    pub fn new(o: Options) -> StreamReader {
        StreamReader::with_capacity(o, COMPACT_MIN)
    }

    pub fn with_capacity(o: Options, bytes: usize) -> StreamReader {
        StreamReader {
            o,
            buf: Vec::with_capacity(bytes),
            cur: Cursor::new(0, 1),
            base_offset: 0,
            eof: false,
            in_comment: false,
            probe: RecordState::new(0),
            probing: false,
            probe_at: 0,
            plain_checked: 0,
            plain_dirty: false,
            state: StreamState::default(),
            un: Unescape::default(),
        }
    }

    /// The buffered bytes.
    #[inline]
    pub fn buffer(&self) -> &[u8] {
        &self.buf
    }

    /// The 1-based line of the next record.
    #[inline]
    pub fn line(&self) -> usize {
        self.cur.line
    }

    /// Bytes of the stream that belong to records already read.
    #[inline]
    pub fn consumed_bytes(&self) -> usize {
        self.base_offset + self.cur.at
    }

    /// Bytes of the buffer that were not read yet.
    #[inline]
    pub fn buffered_bytes(&self) -> usize {
        self.buf.len().saturating_sub(self.cur.at)
    }

    #[inline]
    pub fn is_finished(&self) -> bool {
        self.eof
    }

    fn forget_plain(&mut self) {
        (self.plain_checked, self.plain_dirty) = (0, false);
    }

    #[cold]
    fn drop_consumed(&mut self) {
        let at = self.cur.at;
        self.buf.drain(..at);
        self.base_offset += at;
        self.probe_at = self.probe_at.saturating_sub(at);
        self.plain_checked = self.plain_checked.saturating_sub(at);
        if self.plain_checked == 0 {
            self.plain_dirty = false;
        }
        self.cur.reset(0, self.cur.line);
    }

    fn compact(&mut self) {
        if self.cur.at != 0 {
            self.drop_consumed();
        }
    }

    /// Appends a chunk for [`Self::next_row`] and the other pulls.
    pub fn feed(&mut self, chunk: &[u8]) {
        let (at, n) = (self.cur.at, self.buf.len());
        if at != 0 && (at >= n || at >= COMPACT_MIN && at >= n - at) {
            self.drop_consumed();
        } else if at != 0 && !chunk.is_empty() {
            // The cached block may have ended with the old buffer.
            self.cur.reset(at, self.cur.line);
        }
        self.buf.extend_from_slice(chunk);
    }

    /// Ends the input, which completes a last record without a line break.
    pub fn finish(&mut self) {
        self.eof = true;
        self.probing = false;
        self.forget_plain();
    }

    /// Runs the grammar over the incomplete record at `from`. Returns false
    /// when that record is complete or cannot be judged this way.
    fn seed_probe(&mut self, from: usize) -> bool {
        self.probing = false;
        if can_probe(&self.o) {
            self.probe = RecordState::new(0);
            self.probing = probe_record(&self.buf, from, &self.o, &mut self.probe).is_none();
            self.probe_at = self.buf.len();
        }
        self.probing
    }

    fn pull<S: FieldSink>(&mut self, sink: &mut S) -> Result<StreamStep> {
        let (at, line) = (self.cur.at, self.cur.line);
        let end = if self.eof {
            StreamStep::Eof
        } else {
            StreamStep::NeedMore
        };
        if at >= self.buf.len() {
            return Ok(end);
        }
        if !self.eof && self.probing {
            if probe_record(&self.buf, self.probe_at, &self.o, &mut self.probe).is_none() {
                self.probe_at = self.buf.len();
                return Ok(StreamStep::NeedMore);
            }
            self.probing = false;
        }
        match self.cur.scan_row(&self.buf, &self.o.exact_lines(), sink) {
            Ok(None) => return Ok(end),
            Ok(Some(row)) if row_is_complete(&self.buf, row.next, &self.o, self.eof) => {
                return Ok(StreamStep::Row(row));
            }
            Err(e) if self.eof || e.problem != Problem::UnclosedQuote => {
                self.cur.reset(at, line);
                return Err(e.shifted(self.base_offset));
            }
            _ => {}
        }
        self.cur.reset(at, line);
        self.seed_probe(at);
        Ok(StreamStep::NeedMore)
    }

    /// Pulls the next complete record into `spans`.
    pub fn next_row(&mut self, spans: &mut Vec<FieldSpan>) -> Result<StreamStep> {
        spans.clear();
        let step = self.pull(spans);
        if !matches!(step, Ok(StreamStep::Row(_))) {
            spans.clear();
        }
        step
    }

    /// Pulls the next record into one of its own, which stays valid. Only a
    /// `Row` replaces what `rec` holds.
    pub fn next_record(&mut self, rec: &mut OwnedRecord) -> Result<StreamStep> {
        let mut spans = std::mem::take(&mut rec.spans);
        let step = self.next_row(&mut spans);
        if let Ok(StreamStep::Row(_)) = step {
            rec.fill(&self.buf, &spans, self.o.quote);
        }
        rec.spans = spans;
        step
    }

    /// At the start of a record, skips lines that start with `marker`. False
    /// asks for more input. Comments are not kept, however long they are.
    pub fn skip_comments(&mut self, marker: u8) -> bool {
        let n = self.buf.len();
        while self.cur.at < n {
            let at = self.cur.at;
            if !self.in_comment && self.buf[at] != marker {
                return true;
            }
            self.forget_plain();
            let stop = find2(&self.buf, at, n, b'\r', b'\n');
            let split = stop + 1 == n && self.buf[stop] == b'\r' && !self.eof;
            if stop == n || split {
                self.cur.reset(stop, self.cur.line);
                self.in_comment = !self.eof;
                return self.eof;
            }
            let next = if self.buf[stop] == b'\r' {
                skip_cr(&self.buf, stop)
            } else {
                stop + 1
            };
            self.cur.reset(next, self.cur.line + 1);
            self.in_comment = false;
        }
        self.eof
    }

    /// Pulls the next complete record into `sink`, which sees no field of an
    /// incomplete one.
    pub fn scan_row<S: FieldSink>(&mut self, sink: &mut S) -> Result<StreamStep> {
        if !self.probing
            && let Some(row) = self.cur.try_plain_row(&self.buf, &self.o, true, sink)
        {
            return Ok(StreamStep::Row(row));
        }
        let mut pending = std::mem::take(&mut self.state);
        pending.clear();
        let step = self.pull(&mut pending);
        if let Ok(StreamStep::Row(row)) = step {
            if sink.unescape() {
                self.un.reserve();
            }
            flush(&mut pending, sink, &self.buf, &self.o, &mut self.un);
            sink.on_row(row);
        }
        self.state = pending;
        step
    }

    /// Passes every complete record in the buffer to `sink`.
    pub fn drain_sink<S: FieldSink>(&mut self, sink: &mut S) -> Result<ScanStats> {
        self.compact();
        let mut stats = ScanStats {
            rows: 0,
            fields: 0,
            line: self.cur.line,
        };
        if self.buf.is_empty() {
            return Ok(stats);
        }
        let plan = Plan::new(self.cur.line, self.base_offset);
        let (un, state) = (&mut self.un, &mut self.state);
        let res = scan_stream(&self.buf, sink, plan, &self.o, un, state, self.eof)?;
        if res.consumed > 0 {
            self.buf.drain(..res.consumed);
            self.base_offset += res.consumed;
            self.cur.reset(0, res.line);
            self.probing = false;
            self.forget_plain();
        }
        (stats.rows, stats.fields, stats.line) = (res.rows, res.fields, self.cur.line);
        Ok(stats)
    }

    /// Passes the records that `chunk` completes to `sink`.
    #[inline]
    pub fn feed_sink<S: FieldSink>(&mut self, chunk: &[u8], sink: &mut S) -> Result<ScanStats> {
        self.feed_chunk(chunk, sink, Delivery::Fields)
    }

    /// Counts the records that `chunk` completes.
    pub fn feed_count(&mut self, chunk: &[u8]) -> Result<usize> {
        Ok(self.feed_chunk(chunk, &mut NoopSink, Delivery::Count)?.rows)
    }

    /// Ends the input and counts the last record, if there is one.
    pub fn finish_count(&mut self) -> Result<usize> {
        Ok(self.finish_sink(&mut NoopSink)?.rows)
    }

    /// Ends the input and passes the last record, if there is one, to `sink`.
    pub fn finish_sink<S: FieldSink>(&mut self, sink: &mut S) -> Result<ScanStats> {
        self.finish();
        self.drain_sink(sink)
    }

    #[inline(always)]
    fn feed_chunk<S: FieldSink>(
        &mut self,
        chunk: &[u8],
        sink: &mut S,
        delivery: Delivery,
    ) -> Result<ScanStats> {
        let (head, from) = self.feed_carry(chunk, sink, delivery)?;
        if from == chunk.len() {
            return Ok(head);
        }
        self.feed_direct(&chunk[from..], sink, delivery, head)
    }

    /// Completes only the record that the last chunk left. Returns where in
    /// `chunk` the first record starts that can be read in place.
    #[inline]
    fn feed_carry<S: FieldSink>(
        &mut self,
        chunk: &[u8],
        sink: &mut S,
        delivery: Delivery,
    ) -> Result<(ScanStats, usize)> {
        let all = chunk.len();
        if chunk.is_empty() {
            return Ok((self.drain_sink(sink)?, all));
        }
        self.compact();
        if !can_probe(&self.o) {
            self.buf.extend_from_slice(chunk);
            return Ok((self.drain_sink(sink)?, all));
        }
        if self.buf.is_empty() {
            return Ok((
                ScanStats {
                    line: self.cur.line,
                    ..ScanStats::default()
                },
                0,
            ));
        }
        self.complete_carry(chunk, sink, delivery)
    }

    /// The common case of `feed_carry`: a split line without quotes and CRs.
    fn complete_plain<S: FieldSink>(
        &mut self,
        chunk: &[u8],
        sink: &mut S,
        delivery: Delivery,
    ) -> Option<(ScanStats, usize)> {
        let (have, quote) = (self.buf.len(), self.o.quote);
        let bounded = |n: usize| n <= self.o.max_field_bytes && n < self.o.max_fields_per_row;
        if self.in_comment || self.eof || self.plain_dirty || self.probing || !bounded(have) {
            return None;
        }
        if self.plain_checked < have {
            self.plain_checked = find3(&self.buf, self.plain_checked, have, b'\n', quote, b'\r');
            self.plain_dirty = self.plain_checked < have;
        }
        if self.plain_dirty {
            return None;
        }
        let stop = find3(chunk, 0, chunk.len(), b'\n', quote, b'\r');
        self.plain_dirty = !bounded(have + stop) || stop < chunk.len() && chunk[stop] != b'\n';
        if self.plain_dirty {
            return None;
        }
        let mut stats = ScanStats {
            rows: 0,
            fields: 0,
            line: self.cur.line,
        };
        if stop == chunk.len() {
            self.buf.extend_from_slice(chunk);
            self.plain_checked = have + chunk.len();
            return Some((stats, stop));
        }
        let used = stop + 1;
        stats.rows = 1;
        if delivery == Delivery::Fields {
            self.buf.extend_from_slice(&chunk[..used]);
            stats.fields = scan_plain::<S, false>(&self.buf, &self.o, stats.line, sink).fields;
        }
        self.base_offset += have + used;
        stats.line += 1;
        self.cur.reset(0, stats.line);
        self.plain_checked = 0;
        self.buf.clear();
        Some((stats, used))
    }

    fn complete_carry<S: FieldSink>(
        &mut self,
        chunk: &[u8],
        sink: &mut S,
        delivery: Delivery,
    ) -> Result<(ScanStats, usize)> {
        if let Some(done) = self.complete_plain(chunk, sink, delivery) {
            return Ok(done);
        }
        let all = chunk.len();
        let mut stats = ScanStats {
            rows: 0,
            fields: 0,
            line: self.cur.line,
        };
        // Pulls may have left complete records, or bytes behind the last probe.
        let probed = self.probing && self.probe_at == self.buf.len();
        if !probed && !self.seed_probe(0) {
            stats = self.drain_sink(sink)?;
            if self.buf.is_empty() {
                return Ok((stats, 0));
            }
            self.seed_probe(0);
        }
        let Some(end) = probe_record(chunk, 0, &self.o, &mut self.probe) else {
            self.buf.extend_from_slice(chunk);
            self.probe_at = self.buf.len();
            return Ok((stats, all));
        };
        self.probing = false;
        let have = self.buf.len();
        self.buf.extend_from_slice(&chunk[..end]);
        if sink.unescape() {
            self.un.reserve();
        }
        self.state.clear();
        let (data, line) = (&self.buf, self.cur.line);
        let row = match finish_row(data, 0, 0, line, &self.o, &mut self.state, &mut self.un) {
            Ok(row) if row_is_complete(data, row.next, &self.o, false) => row,
            Err(e) if e.problem != Problem::UnclosedQuote => {
                self.state.clear();
                return Err(e.shifted(self.base_offset));
            }
            _ => {
                // The record goes on behind what the probe took for its end.
                self.state.clear();
                self.buf.extend_from_slice(&chunk[end..]);
                self.plain_dirty = true;
                let more = self.drain_sink(sink)?;
                stats.rows += more.rows;
                stats.fields += more.fields;
                stats.line = more.line;
                return Ok((stats, all));
            }
        };
        flush(&mut self.state, sink, data, &self.o, &mut self.un);
        sink.on_row(row);
        self.base_offset += row.next;
        self.cur.reset(0, row.line);
        self.forget_plain();
        self.buf.clear();
        stats.rows += 1;
        stats.fields += row.fields;
        stats.line = row.line;
        Ok((stats, row.next - have))
    }

    /// Books what was read from `rest` in place, and keeps what was not.
    #[inline(always)]
    fn finish_direct(&mut self, rest: &[u8], head: ScanStats, res: Prefix) -> ScanStats {
        self.base_offset += res.consumed;
        self.cur.line = res.line;
        self.forget_plain();
        if res.consumed < rest.len() {
            self.buf.extend_from_slice(&rest[res.consumed..]);
            self.probing = false;
        }
        ScanStats {
            rows: head.rows + res.rows,
            fields: head.fields + res.fields,
            line: res.line,
        }
    }

    /// The end of a prefix of `rest` that a pass without quotes may read, if
    /// the first bytes suggest that there is one.
    fn plain_end(&self, rest: &[u8]) -> Option<(usize, PlainKind)> {
        let sniff = rest.len().min(256);
        if rest.is_empty() || !can_probe(&self.o) || find(rest, 0, sniff, self.o.quote) < sniff {
            return None;
        }
        let has_cr = find(rest, 0, sniff, b'\r') < sniff;
        let end = bounded_end(rest, &self.o, has_cr);
        // A record that ends with a lone CR must not wait behind the last LF.
        let whole = !has_cr || find(rest, end, rest.len(), b'\r') == rest.len();
        let kind = if has_cr { PlainKind::Cr } else { PlainKind::Lf };
        (end > 0 && whole).then_some((end, kind))
    }

    /// Reads the records of `rest`, whose first one starts there.
    fn feed_direct<S: FieldSink>(
        &mut self,
        rest: &[u8],
        sink: &mut S,
        delivery: Delivery,
        head: ScanStats,
    ) -> Result<ScanStats> {
        let line = self.cur.line;
        let plan = Plan::new(line, self.base_offset);
        let plain = self.plain_end(rest);
        if delivery == Delivery::Count {
            let (mut cut, mut rows) = (0, 0);
            if let Some((end, kind)) = plain.filter(|_| rest.len() >= 128) {
                let found = plain_prefix(&rest[..end], self.o.quote, kind == PlainKind::Cr);
                (cut, rows) = (found.cut, found.rows);
                if found.whole {
                    let res = Prefix {
                        consumed: end,
                        rows,
                        fields: 0,
                        line: line + rows,
                    };
                    let stats = self.finish_direct(rest, head, res);
                    self.plain_checked = rest.len() - end;
                    return Ok(stats);
                }
            }
            let found = count_rows_prefix(rest, cut, line + rows, &self.o, false)
                .map_err(|e| e.shifted(self.base_offset))?;
            let res = Prefix {
                consumed: found.consumed,
                rows: rows + found.rows,
                fields: 0,
                line: found.line,
            };
            return Ok(self.finish_direct(rest, head, res));
        }
        if let Some((end, kind)) = plain
            && is_plain(
                rest,
                rest.len().min(256),
                end,
                self.o.quote,
                kind == PlainKind::Cr,
            )
        {
            let part = &rest[..end];
            let found = if kind == PlainKind::Cr {
                scan_plain::<S, true>(part, &self.o, line, sink)
            } else {
                scan_plain::<S, false>(part, &self.o, line, sink)
            };
            let ScanStats { rows, fields, line } = found;
            let res = Prefix {
                consumed: end,
                rows,
                fields,
                line,
            };
            let stats = self.finish_direct(rest, head, res);
            if kind == PlainKind::Lf {
                self.plain_checked = rest.len() - end;
            }
            return Ok(stats);
        }
        let mut part = rest;
        let mut eof = false;
        if rest.len() >= 256 && can_probe(&self.o) {
            // Records known to be complete can go to the sink at once.
            let safe = count_only::<false>(rest, 0, line, &self.o, false);
            let safe = safe.map_or(0, |c| c.consumed);
            if safe > 0 {
                (part, eof) = (&rest[..safe], true);
            }
        }
        let (un, state) = (&mut self.un, &mut self.state);
        let res = scan_stream(part, sink, plan, &self.o, un, state, eof)?;
        Ok(self.finish_direct(rest, head, res))
    }

    /// [`Self::feed_sink`] for sinks that need only some fields.
    pub fn feed_projected<S: QuotedSink + PlainSink + FieldSink>(
        &mut self,
        chunk: &[u8],
        sink: &mut S,
    ) -> Result<ScanStats> {
        let (head, from) = self.feed_carry(chunk, sink, Delivery::Fields)?;
        if from == chunk.len() {
            return Ok(head);
        }
        let data = &chunk[from..];
        if data.len() >= 128 && sink.accepts() {
            let end = bounded_end(data, &self.o, false);
            let sniff = end.min(256);
            // Most input with quotes shows them early.
            if end > 0
                && is_plain(data, 0, sniff, self.o.quote, false)
                && is_plain(data, sniff, end, self.o.quote, false)
            {
                let res = visit_plain(&data[..end], self.o.delimiter, self.cur.line, sink);
                return Ok(self.finish_direct(data, head, res));
            }
        }
        if sink.accepts_quoted() && can_probe(&self.o) && data.len() >= 65 {
            let res = visit_quoted(data, &self.o, self.cur.line, sink);
            if res.consumed > 0 {
                let head = ScanStats {
                    rows: head.rows + res.rows,
                    fields: head.fields + res.fields,
                    line: res.line,
                };
                self.base_offset += res.consumed;
                self.cur.line = res.line;
                let rest = &data[res.consumed..];
                if rest.is_empty() {
                    return Ok(head);
                }
                return self.feed_direct(rest, sink, Delivery::Fields, head);
            }
        }
        self.feed_direct(data, sink, Delivery::Fields, head)
    }
}

/// Where to cut a read: behind an LF in its second half. This is only a hint;
/// the LF may be quoted.
pub fn chunk_cut(data: &[u8]) -> usize {
    last_line(data, data.len() / 2).unwrap_or(data.len())
}
