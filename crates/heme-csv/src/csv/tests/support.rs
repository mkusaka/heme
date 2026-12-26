//! Sinks and small helpers that the ported tests share.
pub(super) use crate::count::{plain_count, plain_kind};
pub use crate::cursor::for_each_record;
pub(super) use crate::escape::{
    unescape_drop64, unescape_scalar, unescape_short_drops, unescape_short_pairs, unescape_straddle,
};
pub(super) use crate::grammar::count_newlines;
pub(super) use crate::write::find_quote_need;
pub use crate::*;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

/// Runs of every seeded test.
pub const SEEDS: u64 = if cfg!(miri) { 1 } else { 24 };

/// A stream of random choices.
pub struct Tape(u64);

impl Tape {
    pub fn new(seed: u64) -> Tape {
        Tape(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66_D1CE_4E5B)
    }

    /// Any number below `n`.
    pub fn pick(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n
    }

    pub fn bool(&mut self) -> bool {
        self.pick(2) == 1
    }

    pub fn uint_span(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.pick(hi - lo + 1)
    }
}

/// Counts allocations of the current thread.
struct Counting;

thread_local! {
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: everything is passed on to the system allocator. Counting neither
// allocates nor unwinds.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.set(ALLOCATIONS.get() + 1);
        // SAFETY: the caller upholds the contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller upholds the contract, and `ptr` came from `System`.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATIONS.set(ALLOCATIONS.get() + 1);
        // SAFETY: the caller upholds the contract, and `ptr` came from `System`.
        unsafe { System.realloc(ptr, layout, size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

/// Runs `f`, which may allocate at most `max` times.
fn with_allocations<T>(max: usize, f: impl FnOnce() -> T) -> T {
    let before = ALLOCATIONS.get();
    let done = f();
    let used = ALLOCATIONS.get() - before;
    assert!(used <= max, "{used} allocations, allowed are {max}");
    done
}

pub fn count_rows_linear_budget(data: &[u8], opts: Options) -> Result<usize> {
    with_allocations(0, || count_rows(data, &opts))
}

pub fn scan_all_noop_budget(data: &[u8], opts: Options) -> Result<ScanStats> {
    with_allocations(0, || scan_all(data, &opts, &mut NoopSink))
}

pub fn feed_count_1byte_budget(r: &mut StreamReader, data: &[u8]) -> Result<usize> {
    with_allocations(32, || data.chunks(1).map(|b| r.feed_count(b)).sum())
}

/// The records of `reps` chunks, and the most bytes left between them.
pub fn feed_sink_steady_budget(
    r: &mut StreamReader,
    chunk: &[u8],
    reps: usize,
) -> Result<(usize, usize)> {
    with_allocations(0, || {
        let (mut rows, mut max_carry) = (0, 0);
        for _ in 0..reps {
            rows += r.feed_sink(chunk, &mut NoopSink)?.rows;
            max_carry = max_carry.max(r.buffered_bytes());
        }
        Ok((rows, max_carry))
    })
}

pub const fn fault(problem: Problem, line: usize, offset: usize) -> Error {
    Error {
        problem,
        line,
        offset,
    }
}

pub fn push_rep(b: &mut Vec<u8>, ch: u8, n: usize) {
    b.resize(b.len() + n, ch);
}

pub fn push_num(b: &mut Vec<u8>, n: impl std::fmt::Display) {
    b.extend_from_slice(n.to_string().as_bytes());
}

/// The first `x` in `data[lo..hi]`, or `hi`.
pub fn find(data: &[u8], lo: usize, hi: usize, x: u8) -> usize {
    let hit = data[lo..hi].iter().position(|b| *b == x);
    hit.map_or(hi, |p| lo + p)
}

pub fn plain_count_crlf_prefix(data: &[u8], quote: u8) -> (usize, usize, bool) {
    let c = plain_count::<true>(data, quote);
    (c.cut, c.rows, c.whole)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LineTrack {
    Off,
    On,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PrefixEnd {
    More,
    Eof,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FieldLog {
    Discard,
    Record,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FieldDecode {
    Raw,
    Unescape,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RowPull {
    ScanOnly,
    AlsoNextRow,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProjRoute {
    Fallback,
    Plain,
    Quoted,
}

#[derive(Clone, Copy)]
pub enum Cols<'a> {
    All,
    Pick(&'a [usize]),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnescField {
    EndsAndMidEven,
    EndsAndMidOdd,
    AllPairsLead,
    AllPairsTrail,
    EndPair,
    Clean,
    LoneAt0And2,
    EndTriple,
    AllQuotes,
}

impl UnescField {
    pub fn is_paired(self, len: usize) -> bool {
        match self {
            UnescField::EndsAndMidOdd => len != 3,
            UnescField::LoneAt0And2 | UnescField::EndTriple => false,
            UnescField::AllQuotes => len.is_multiple_of(2),
            _ => true,
        }
    }
}

const FNV_INIT: u64 = 0xcbf2_9ce4_8422_2325;

fn fnv_mix(h: u64, v: usize) -> u64 {
    (h ^ v as u64).wrapping_mul(0x0100_0000_01b3)
}

/// Hashes everything it is given. `hash` covers content and widths only, so
/// that passes with and without lines can be compared.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DigestSink {
    pub decode: FieldDecode,
    pub rows: usize,
    pub fields: usize,
    pub bytes: usize,
    pub plain: usize,
    pub quoted: usize,
    pub escaped: usize,
    pub bad_len: usize,
    pub bad_line: usize,
    pub last_line: usize,
    pub max_line: usize,
    pub hash: u64,
    pub line_hash: u64,
}

impl DigestSink {
    pub fn new(decode: FieldDecode) -> DigestSink {
        DigestSink {
            decode,
            rows: 0,
            fields: 0,
            bytes: 0,
            plain: 0,
            quoted: 0,
            escaped: 0,
            bad_len: 0,
            bad_line: 0,
            last_line: 0,
            max_line: 0,
            hash: FNV_INIT,
            line_hash: FNV_INIT,
        }
    }
}

impl FieldSink for DigestSink {
    fn unescape(&self) -> bool {
        self.decode == FieldDecode::Unescape
    }

    fn on_field(&mut self, field: &[u8], _opts: &Options, span: FieldSpan) {
        self.fields += 1;
        self.bytes += field.len();
        match span.quoting {
            Quoting::Plain => self.plain += 1,
            Quoting::Quoted => self.quoted += 1,
            Quoting::Escaped => self.escaped += 1,
        }
        if self.decode == FieldDecode::Raw && field.len() != span.end - span.start {
            self.bad_len += 1;
        }
        let h = fnv_mix(self.hash, field.len());
        self.hash = field.iter().fold(h, |h, b| fnv_mix(h, usize::from(*b)));
    }

    fn on_row(&mut self, row: Row) {
        self.max_line = self.max_line.max(row.line);
        if self.rows > 0 && row.line < self.last_line {
            self.bad_line += 1;
        }
        self.rows += 1;
        self.last_line = row.line;
        self.hash = fnv_mix(self.hash, row.fields);
        self.line_hash = fnv_mix(self.line_hash, row.line);
    }
}

/// Feeds whole records to a [`DigestSink`], so that both kinds of visitors can
/// be compared.
pub struct RowDigestSink {
    pub inner: DigestSink,
    scratch: Vec<u8>,
}

pub fn row_digest_sink() -> RowDigestSink {
    RowDigestSink {
        inner: DigestSink::new(FieldDecode::Unescape),
        scratch: vec![],
    }
}

impl RowSink for RowDigestSink {
    fn on_row(&mut self, data: &[u8], opts: &Options, row: Row, fields: &[FieldSpan]) {
        if fields.len() != row.fields {
            self.inner.bad_len += 1;
        }
        for sp in fields {
            if sp.quoting == Quoting::Escaped {
                unescape_into(data, opts, sp.start, sp.end, &mut self.scratch);
                self.inner.on_field(&self.scratch, opts, *sp);
            } else {
                self.inner.on_field(sp.slice(data), opts, *sp);
            }
        }
        FieldSink::on_row(&mut self.inner, row);
    }
}

/// Records everything it is given.
#[derive(Default)]
pub struct RecSink {
    do_unescape: bool,
    pub rows: Vec<Vec<Vec<u8>>>,
    pub quotings: Vec<Vec<Quoting>>,
    pub row_lines: Vec<usize>,
    pub cur_fields: Vec<Vec<u8>>,
    cur_quotings: Vec<Quoting>,
    pub on_field_calls: usize,
    pub on_row_calls: usize,
    pub quoted_rows: usize,
    pub rollbacks: usize,
    pub field_count_mismatch: bool,
    want_opts: Option<Options>,
    pub opts_mismatch: usize,
    pub seen_track_true: usize,
    pub seen_track_false: usize,
}

pub fn rec_sink_new(do_unescape: bool) -> RecSink {
    RecSink {
        do_unescape,
        ..RecSink::default()
    }
}

pub fn obs_sink(opts: Options) -> RecSink {
    RecSink {
        want_opts: Some(opts),
        ..RecSink::default()
    }
}

impl RecSink {
    fn push(&mut self, field: &[u8], span: FieldSpan) {
        self.on_field_calls += 1;
        self.cur_fields.push(field.to_vec());
        self.cur_quotings.push(span.quoting);
    }
}

impl FieldSink for RecSink {
    fn unescape(&self) -> bool {
        self.do_unescape
    }

    fn on_field(&mut self, field: &[u8], opts: &Options, span: FieldSpan) {
        if opts.track_lines {
            self.seen_track_true += 1;
        } else {
            self.seen_track_false += 1;
        }
        if self.want_opts.is_some_and(|w| w != *opts) {
            self.opts_mismatch += 1;
        }
        self.push(field, span);
    }

    fn on_row(&mut self, row: Row) {
        self.on_row_calls += 1;
        self.field_count_mismatch |= self.cur_fields.len() != row.fields;
        self.rows.push(std::mem::take(&mut self.cur_fields));
        self.quotings.push(std::mem::take(&mut self.cur_quotings));
        self.row_lines.push(row.line);
    }
}

impl PlainSink for RecSink {
    fn accepts(&self) -> bool {
        false
    }

    fn next_column(&self) -> Option<usize> {
        None
    }

    fn on_plain_field(&mut self, _field: &[u8]) {}

    fn on_plain_row(&mut self, _raw: &[u8], _row: Row) {}
}

impl QuotedSink for RecSink {
    fn accepts_quoted(&self) -> bool {
        !self.do_unescape
    }

    fn next_quoted_col(&self) -> Option<usize> {
        Some(self.cur_fields.len())
    }

    fn on_quoted_field(&mut self, field: &[u8], span: FieldSpan, _need_quotes: bool) {
        self.push(field, span);
    }

    fn on_quoted_row(&mut self, _raw: &[u8], _has_quote: bool, row: Row) {
        self.quoted_rows += 1;
        self.on_row(row);
    }

    fn rollback_row(&mut self) {
        self.rollbacks += 1;
        self.cur_fields.clear();
        self.cur_quotings.clear();
    }
}

/// Takes some or all columns, by the route it is told to accept.
pub struct ProjSink {
    pub route: ProjRoute,
    log: FieldLog,
    cols: Option<Vec<usize>>,
    pub quote_flags: Vec<bool>,
    pub rows: Vec<Row>,
    pub field_rows: Vec<usize>,
    pub field_cols: Vec<usize>,
    pub fields: Vec<Vec<u8>>,
    pub chunk_raw: Vec<u8>,
    sel_idx: usize,
    col: usize,
    pub quote_flag_mismatch: bool,
    pub plain_rows: usize,
    pub quoted_rows: usize,
    pub fallback_rows: usize,
    pub bad: bool,
}

pub fn proj_sink(route: ProjRoute, cols: Cols, log: FieldLog) -> ProjSink {
    ProjSink {
        route,
        log,
        cols: match cols {
            Cols::All => None,
            Cols::Pick(xs) => Some(xs.to_vec()),
        },
        quote_flags: vec![],
        rows: vec![],
        field_rows: vec![],
        field_cols: vec![],
        fields: vec![],
        chunk_raw: vec![],
        sel_idx: 0,
        col: 0,
        quote_flag_mismatch: false,
        plain_rows: 0,
        quoted_rows: 0,
        fallback_rows: 0,
        bad: false,
    }
}

impl ProjSink {
    fn want(&self) -> Option<usize> {
        match &self.cols {
            None => Some(self.col),
            Some(xs) => xs.get(self.sel_idx).copied(),
        }
    }

    fn take(&mut self, col: usize, field: &[u8]) {
        if self.cols.is_some() {
            self.sel_idx += 1;
        }
        if self.log == FieldLog::Record {
            self.field_rows.push(self.rows.len());
            self.field_cols.push(col);
            self.fields.push(field.to_vec());
        }
    }

    fn end_row(&mut self, row: Row) {
        self.rows.push(row);
        (self.col, self.sel_idx) = (0, 0);
    }
}

impl FieldSink for ProjSink {
    fn unescape(&self) -> bool {
        false
    }

    fn on_field(&mut self, field: &[u8], _opts: &Options, _span: FieldSpan) {
        let (col, want) = (self.col, self.want());
        self.col += 1;
        if want == Some(col) {
            self.take(col, field);
        }
    }

    fn on_row(&mut self, row: Row) {
        self.bad |= self.col != row.fields;
        self.end_row(row);
        self.fallback_rows += 1;
    }
}

impl PlainSink for ProjSink {
    fn accepts(&self) -> bool {
        self.route == ProjRoute::Plain
    }

    fn next_column(&self) -> Option<usize> {
        self.want()
    }

    fn on_plain_field(&mut self, field: &[u8]) {
        let Some(col) = self.want() else {
            self.bad = true;
            return;
        };
        self.take(col, field);
        self.col = col + 1;
    }

    fn on_plain_row(&mut self, raw: &[u8], row: Row) {
        self.bad |= raw.last() != Some(&b'\n') || (raw.len() == 1) != (row.fields == 0);
        self.bad |= self.cols.is_none() && self.col != row.fields;
        if self.log == FieldLog::Record {
            self.chunk_raw.extend_from_slice(raw);
        }
        self.end_row(row);
        self.plain_rows += 1;
    }
}

impl QuotedSink for ProjSink {
    fn accepts_quoted(&self) -> bool {
        self.route == ProjRoute::Quoted
    }

    fn next_quoted_col(&self) -> Option<usize> {
        self.want()
    }

    fn on_quoted_field(&mut self, _field: &[u8], _span: FieldSpan, _need_quotes: bool) {}

    fn on_quoted_row(&mut self, raw: &[u8], has_quote: bool, row: Row) {
        self.quote_flag_mismatch |= has_quote != raw.contains(&b'"');
        self.quote_flags.push(has_quote);
        self.quoted_rows += 1;
        self.end_row(row);
    }

    fn rollback_row(&mut self) {
        (self.col, self.sel_idx) = (0, 0);
    }
}
