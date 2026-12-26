//! The driver of all commands: reading, the byte order mark, the first record,
//! and feeding chunks to the sink of the command.
use super::columns::{Header, write_name};
use super::json::Json;
use super::plain::scan_lines;
use super::sinks::{Filter, Select, Slice, Tsv};
use super::stats::Stats;
use crate::cli::{Command, Opts};
use crate::fault::{Fault, Res, io};
use crate::host::{Host, retry};
use crate::out::{self, Out, write_row};
use heme_csv::{
    self as csv, FieldSink, NoopSink, Options, PlainSink, QuotedSink, StreamReader, StreamStep,
};

pub const CHUNK: usize = 1 << 16;

/// Sinks that depend on columns exist only after the first record.
pub enum Active {
    AwaitHeader,
    Count { rows: usize, cols: usize },
    Stats { stats: Stats, cols: usize },
    Select(Select),
    Filter(Box<Filter>),
    Slice(Slice),
    Tsv(Tsv),
    Json(Json),
    Finished,
}

pub struct StreamState {
    pub o: Opts,
    pub reader: StreamReader,
    /// The first bytes, until they are enough to tell whether there is a BOM.
    bom: Option<Vec<u8>>,
    pub bom_skipped: usize,
    /// Records and bytes that never went through `reader`.
    pub fast_rows: usize,
    pub fast_bytes: usize,
    pub sink: Active,
}

/// Whether the reader gets whole chunks or gives single records.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Pull,
    Chunk,
}

/// The longest prefix of whole lines in which no record can break a limit.
pub fn whole_lines(data: &[u8], o: &Options) -> usize {
    let breaks = |b: u8| b == b'\n' || b == b'\r';
    let odd = o.delimiter == o.quote || breaks(o.delimiter) || breaks(o.quote);
    if odd || data.len() > o.max_fields_per_row.min(o.max_field_bytes) {
        return 0;
    }
    memchr::memrchr(b'\n', data).map_or(0, |i| i + 1)
}

fn feed<S: FieldSink>(
    reader: &mut StreamReader,
    chunk: &[u8],
    mode: Mode,
    sink: &mut S,
) -> csv::Result<usize> {
    if mode == Mode::Chunk {
        return Ok(reader.feed_sink(chunk, sink)?.rows);
    }
    let step = reader.scan_row(sink)?;
    Ok(usize::from(matches!(step, StreamStep::Row(_))))
}

fn project<S: QuotedSink + PlainSink + FieldSink>(
    reader: &mut StreamReader,
    chunk: &[u8],
    mode: Mode,
    sink: &mut S,
) -> csv::Result<usize> {
    if mode == Mode::Chunk {
        return Ok(reader.feed_projected(chunk, sink)?.rows);
    }
    feed(reader, chunk, mode, sink)
}

impl StreamState {
    pub fn new(o: Opts) -> StreamState {
        let (opts, comment) = (o.dialect, o.comment);
        let sink = match o.command {
            Command::Dump => Active::Json(Json::arrays(true)),
            Command::ToTsv => Active::Tsv(Tsv::new(opts, comment)),
            Command::Slice if !o.headers => Active::Slice(o.slice()),
            Command::ToJson if !o.headers => Active::Json(Json::arrays(false)),
            _ => Active::AwaitHeader,
        };
        StreamState {
            reader: StreamReader::with_capacity(opts, 4096),
            bom: o.bom.then(Vec::new),
            bom_skipped: 0,
            fast_rows: 0,
            fast_bytes: 0,
            sink,
            o,
        }
    }

    /// Tries to read the first record and to set up the sink with it.
    fn header(&mut self, host: &mut dyn Host) -> Res<bool> {
        if let Some(marker) = self.o.comment
            && !self.reader.skip_comments(marker)
        {
            return Ok(false);
        }
        let line = self.reader.line();
        let mut spans = vec![];
        let step = if self.o.command == Command::Count {
            // Counting needs no spans, however many there are.
            self.reader.scan_row(&mut NoopSink)
        } else {
            self.reader.next_row(&mut spans)
        };
        let row = match step.map_err(|e| e.shifted(self.bom_skipped))? {
            StreamStep::NeedMore => return Ok(false),
            StreamStep::Eof => None,
            StreamStep::Row(row) => Some(row),
        };
        let (o, data) = (&self.o, self.reader.buffer());
        let (opts, named) = (&o.dialect, o.headers);
        let cols = row.map_or(0, |r| r.fields);
        let header = Header {
            data,
            spans: &spans,
            opts,
            width: cols,
            named,
        };
        self.sink = match o.command {
            Command::Count => Active::Count {
                rows: usize::from(row.is_some() && !named),
                cols,
            },
            Command::Stats => {
                let mut stats = Stats::new(header.column(&o.args[0])?, opts.quote);
                if !named && let Some(span) = spans.get(stats.target) {
                    let mut field = vec![];
                    if span.quoting == csv::Quoting::Escaped {
                        csv::unescape_into(data, opts, span.start, span.end, &mut field);
                        stats.add(&field);
                    } else {
                        stats.add(span.slice(data));
                    }
                }
                Active::Stats { stats, cols }
            }
            Command::Headers => {
                let mut out = Out::default();
                for (i, span) in spans.iter().enumerate() {
                    write_name(&mut out, i, data, *span, opts);
                    out.check(host)?;
                }
                out.flush(host)?;
                Active::Finished
            }
            Command::Select => {
                let mut s = Select::new(*opts, o.comment, header.columns(&o.args[0])?);
                if row.is_some() {
                    s.record(data, &spans);
                    s.out.check(host)?;
                }
                Active::Select(s)
            }
            Command::Filter => {
                let op = o.op.expect("parsed with the command");
                let column = header.column(&o.args[0])?;
                let mut s = Filter::new(*opts, o.comment, column, op, &o.args[2]);
                if row.is_some() && (named || s.matches(data, &spans)) {
                    write_row(&mut s.out, data, &spans, opts);
                    s.out.check(host)?;
                }
                Active::Filter(Box::new(s))
            }
            Command::Slice => {
                let mut s = o.slice();
                if row.is_some() {
                    write_row(&mut s.out, data, &spans, opts);
                    s.out.check(host)?;
                }
                Active::Slice(s)
            }
            Command::ToJson => {
                let mut s = Json::objects(data, &spans, opts, line);
                s.line = self.reader.line();
                Active::Json(s)
            }
            Command::Index | Command::Dump | Command::ToTsv => Active::Finished,
        };
        Ok(true)
    }

    /// Tries the pass of the command over whole lines without quotes. Returns
    /// how much of `chunk` that took. `clean` is for `Json::begin`.
    fn plain(&mut self, host: &mut dyn Host, chunk: &[u8], clean: &mut bool) -> Res<usize> {
        let opts = &self.o.dialect;
        let end = whole_lines(chunk, opts);
        if end == 0 {
            return Ok(0);
        }
        let data = &chunk[..end];
        let rows = match &mut self.sink {
            Active::Stats { stats, .. } => stats.add_plain(data, opts.delimiter),
            Active::Select(s) => s.plain(host, data)?,
            Active::Slice(s) => s.plain(host, data)?,
            Active::Tsv(s) => s.plain(host, data)?,
            Active::Filter(s) => s.plain(host, data)?,
            Active::Json(s) => {
                let done = s.plain(host, data, opts, &mut self.fast_rows, clean)?;
                *clean &= end == chunk.len();
                self.fast_bytes += done;
                return Ok(done);
            }
            _ => None,
        };
        let Some(rows) = rows else {
            return Ok(0);
        };
        self.fast_rows += rows;
        self.fast_bytes += end;
        Ok(end)
    }

    /// Rows outside of the window are only counted. `None` if some are inside.
    fn slice_outside(&mut self, chunk: &[u8]) -> csv::Result<Option<usize>> {
        let Active::Slice(s) = &mut self.sink else {
            return Ok(None);
        };
        let reader = &mut self.reader;
        let carry = reader.buffered_bytes();
        // Every record takes at least one byte.
        if s.is_over() || s.before() > 0 && carry + chunk.len() <= s.before() {
            let rows = reader.feed_count(chunk)?;
            s.advance(rows);
            return Ok(Some(rows));
        }
        if s.before() == 0 || carry > 0 {
            return Ok(None);
        }
        let at = reader.consumed_bytes();
        let found = csv::count_rows_prefix(chunk, 0, reader.line(), &self.o.dialect, false)
            .map_err(|e| e.shifted(at))?;
        if found.consumed == 0 || found.rows > s.before() {
            return Ok(None);
        }
        s.advance(found.rows);
        // As upstream, lines count from here on as if each of these records had
        // been a single one.
        self.fast_bytes += found.consumed;
        self.fast_rows += found.rows;
        let rest = &chunk[found.consumed..];
        if rest.is_empty() {
            return Ok(Some(found.rows));
        }
        let (lines, bytes) = (found.rows, found.consumed);
        let more = reader
            .feed_sink(rest, s)
            .map_err(|e| e.shifted(bytes).shifted_lines(lines))?;
        Ok(Some(found.rows + more.rows))
    }

    /// Feeds `chunk`, or pulls one record. Returns the number of records.
    fn step(&mut self, host: &mut dyn Host, chunk: &[u8], mode: Mode, clean: bool) -> Res<usize> {
        let (lines, bytes) = (self.fast_rows, self.fast_bytes + self.bom_skipped);
        let moved = |e: csv::Error| e.shifted(bytes).shifted_lines(lines);
        if mode == Mode::Chunk
            && !chunk.is_empty()
            && let Some(rows) = self.slice_outside(chunk).map_err(moved)?
        {
            return Ok(rows);
        }
        let reader = &mut self.reader;
        let (rows, out) = match &mut self.sink {
            Active::Count { rows, .. } => {
                if mode == Mode::Chunk
                    && chunk.len() >= 128
                    && chunk.ends_with(b"\r\n")
                    && reader.buffered_bytes() == 0
                    && whole_lines(chunk, &self.o.dialect) == chunk.len()
                    && let Some((_, n)) = scan_lines(chunk, self.o.dialect.quote)
                {
                    self.fast_rows += n;
                    self.fast_bytes += chunk.len();
                    *rows += n;
                    return Ok(n);
                }
                let n = if mode == Mode::Chunk {
                    reader.feed_count(chunk)
                } else {
                    feed(reader, chunk, mode, &mut NoopSink)
                };
                let n = n.map_err(moved)?;
                *rows += n;
                return Ok(n);
            }
            Active::Stats { stats, .. } => {
                return Ok(project(reader, chunk, mode, stats).map_err(moved)?);
            }
            Active::Select(s) => (project(reader, chunk, mode, s), &mut s.out),
            Active::Filter(s) => (project(reader, chunk, mode, s.as_mut()), &mut s.out),
            Active::Slice(s) => (project(reader, chunk, mode, s), &mut s.out),
            Active::Tsv(s) => {
                let has_tab = |data: &[u8]| memchr::memchr(b'\t', data).is_some();
                s.tabs = mode == Mode::Pull || has_tab(chunk) || has_tab(reader.buffer());
                (project(reader, chunk, mode, s), &mut s.out)
            }
            Active::Json(s) => {
                let line = reader.line();
                if mode == Mode::Chunk {
                    let carry = &reader.buffer()[reader.buffer().len() - reader.buffered_bytes()..];
                    s.begin(carry, chunk, clean, &self.o.dialect, line);
                } else {
                    s.begin_record(line);
                }
                let res = project(reader, chunk, mode, s);
                // A bad field precedes whatever ended the pass.
                if let Some((line, byte)) = s.bad {
                    return Err(Fault::Utf8 {
                        line: line + lines,
                        byte,
                    });
                }
                (res, &mut s.out)
            }
            Active::AwaitHeader | Active::Finished => return Ok(0),
        };
        let rows = rows.map_err(moved)?;
        out.check(host)?;
        Ok(rows)
    }

    fn records(&mut self, host: &mut dyn Host, chunk: &[u8]) -> Res<()> {
        let (mut rest, mut clean) = (chunk, false);
        let plain =
            chunk.len() >= 128 && self.o.comment.is_none() && self.reader.buffered_bytes() == 0;
        if plain {
            let done = self.plain(host, chunk, &mut clean)?;
            if done == chunk.len() {
                return Ok(());
            }
            clean &= done == 0;
            rest = &chunk[done..];
        }
        // Repeated columns or long keys can turn a chunk into gigabytes, so look
        // at the output after every record.
        let wide = match &self.sink {
            Active::Json(s) => s.is_wide(),
            Active::Select(s) => s.width() > 64,
            _ => false,
        };
        if self.o.comment.is_none() && !wide {
            self.step(host, rest, Mode::Chunk, clean)?;
            return Ok(());
        }
        if !rest.is_empty() {
            self.reader.feed(rest);
        }
        loop {
            if let Some(marker) = self.o.comment
                && !self.reader.skip_comments(marker)
            {
                return Ok(());
            }
            if self.step(host, rest, Mode::Pull, false)? == 0 {
                return Ok(());
            }
        }
    }

    /// Takes input behind the BOM. True when the command is done.
    fn feed_text(&mut self, host: &mut dyn Host, chunk: &[u8]) -> Res<bool> {
        let mut rest = chunk;
        if chunk.is_empty() {
            return Ok(false);
        }
        if matches!(self.sink, Active::AwaitHeader) {
            // The first line usually is the header. If its end is quoted, the
            // reader decides again with all of the chunk.
            let end = memchr::memchr(b'\n', chunk).map_or(chunk.len(), |i| i + 1);
            self.reader.feed(&chunk[..end]);
            rest = &chunk[end..];
            if !self.header(host)? {
                if rest.is_empty() {
                    return Ok(false);
                }
                self.reader.feed(rest);
                rest = &[];
                if !self.header(host)? {
                    return Ok(false);
                }
            }
            if matches!(self.sink, Active::Finished) {
                return Ok(true);
            }
        }
        self.records(host, rest)?;
        Ok(false)
    }

    /// Takes any piece of the input. True when the command is done early.
    pub fn feed(&mut self, host: &mut dyn Host, chunk: &[u8]) -> Res<bool> {
        if matches!(self.sink, Active::Finished) {
            return Ok(true);
        }
        let Some(mut start) = self.bom.take() else {
            return self.feed_text(host, chunk);
        };
        let need = (3 - start.len()).min(chunk.len());
        start.extend_from_slice(&chunk[..need]);
        let bom = b"\xEF\xBB\xBF";
        if start.len() < 3 && bom.starts_with(&start) {
            self.bom = Some(start);
            return Ok(false);
        }
        self.bom_skipped = csv::bom_len(&start);
        if start.len() == need {
            return self.feed_text(host, &chunk[self.bom_skipped..]);
        }
        let done = self.bom_skipped == 0 && self.feed_text(host, &start)?;
        Ok(done || self.feed_text(host, &chunk[need..])?)
    }

    /// Ends the input.
    pub fn end(&mut self, host: &mut dyn Host) -> Res<()> {
        if let Some(start) = self.bom.take()
            && self.feed_text(host, &start)?
        {
            return Ok(());
        }
        self.reader.finish();
        if matches!(self.sink, Active::AwaitHeader) {
            self.header(host)?;
        }
        self.records(host, &[])
    }

    /// Writes the result, or what is left of it.
    pub fn finish(&mut self, host: &mut dyn Host) -> Res<()> {
        let out = match &mut self.sink {
            Active::Count { rows, cols } => {
                return out::write(host, format!("{rows}\t{cols}\n").as_bytes());
            }
            Active::Stats { stats, .. } => {
                return out::write(host, stats.values.render().as_bytes());
            }
            Active::Select(s) => &mut s.out,
            Active::Filter(s) => &mut s.out,
            Active::Slice(s) => &mut s.out,
            Active::Tsv(s) => &mut s.out,
            Active::Json(s) => &mut s.out,
            Active::AwaitHeader | Active::Finished => return Ok(()),
        };
        out.flush(host)
    }
}

/// Runs a command over everything that `read` gives. `reduce` may finish it
/// after the first chunk.
pub fn run(
    host: &mut dyn Host,
    o: Opts,
    name: &str,
    mut read: impl FnMut(&mut dyn Host, &mut [u8]) -> std::io::Result<usize>,
    mut reduce: impl FnMut(&mut dyn Host, &mut StreamState) -> bool,
) -> Res<()> {
    // `headers` answers as soon as the first line arrives.
    let early = o.command == Command::Headers;
    let mut may_split = o.jobs > 1;
    let mut st = StreamState::new(o);
    let mut buf = vec![0; CHUNK];
    let (mut len, mut eof) = (0, false);
    while !eof {
        while len < CHUNK {
            let got = retry(|| read(host, &mut buf[len..])).map_err(io(name))?;
            len += got;
            eof = got == 0;
            if eof || early {
                break;
            }
        }
        if len > 0 {
            // Chunks that end with a line leave no record split.
            let end = if eof || early {
                len
            } else {
                csv::chunk_cut(&buf[..len])
            };
            if st.feed(host, &buf[..end])? {
                return st.finish(host);
            }
            if may_split && !eof && !matches!(st.sink, Active::AwaitHeader) {
                if reduce(host, &mut st) {
                    return st.finish(host);
                }
                may_split = false;
            }
            buf.copy_within(end..len, 0);
            len -= end;
        }
    }
    st.end(host)?;
    st.finish(host)
}
