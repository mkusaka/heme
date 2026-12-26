//! What a pass over the input needs to know: where it starts, how many records
//! it takes, and where the fields of an unfinished record go.
use crate::escape::{Unescape, emit_quoted, emit_raw};
use crate::types::{FieldSink, FieldSpan, NoopSink, Options, Quoting, Row};

/// What a pass consumed, and the line of the next record.
#[derive(Clone, Copy, Default)]
pub(crate) struct Prefix {
    pub consumed: usize,
    pub rows: usize,
    pub fields: usize,
    pub line: usize,
}

/// The masks of one block, kept between single records.
#[derive(Clone, Copy, Default)]
pub(crate) struct Block {
    pub base: usize,
    pub delim: u64,
    pub quote: u64,
    pub lf: u64,
    pub cr: u64,
}

/// A place whose line is known. Lazy passes count from it when they fail.
#[derive(Clone, Copy, Default)]
pub(crate) struct Origin {
    pub at: usize,
    pub line: usize,
}

/// Where a pass starts. Errors are relative to `base_offset`.
#[derive(Clone, Copy, Default)]
pub(crate) struct Plan {
    pub start: usize,
    pub line: usize,
    pub origin: Origin,
    pub base_offset: usize,
    pub block: Option<Block>,
}

impl Plan {
    #[inline(always)]
    pub fn new(line: usize, base_offset: usize) -> Plan {
        Plan {
            line,
            origin: Origin { at: 0, line },
            base_offset,
            ..Plan::default()
        }
    }

    #[inline(always)]
    pub fn cache(&mut self, block: Block, next: usize) {
        self.block = (next >= block.base && next - block.base < 64).then_some(block);
    }
}

/// How many records one pass hands back: all of them, one, or a batch.
pub(crate) const ALL: usize = 0;
pub(crate) const ONE: usize = 1;
pub(crate) const BATCH: usize = 64;

#[inline(always)]
pub(crate) fn batch_full(limit: usize, rows: usize, fields: usize) -> bool {
    limit != ALL && (rows >= limit || fields >= 192)
}

/// Where fields after the last complete record go. A direct pass has the end of
/// the input in view and emits them; a stream defers them.
pub(crate) trait Pending: FieldSink {
    const BUFFERED: bool;
    fn clear(&mut self);
    fn push(&mut self, span: FieldSpan);
    fn len(&self) -> usize;
    fn all_plain(&self) -> bool;
    fn span(&self, i: usize) -> FieldSpan;
}

impl Pending for NoopSink {
    const BUFFERED: bool = false;

    #[inline(always)]
    fn clear(&mut self) {}

    #[inline(always)]
    fn push(&mut self, _span: FieldSpan) {}

    #[inline(always)]
    fn len(&self) -> usize {
        0
    }

    #[inline(always)]
    fn all_plain(&self) -> bool {
        true
    }

    #[inline(always)]
    fn span(&self, _i: usize) -> FieldSpan {
        FieldSpan::EMPTY
    }
}

/// Fields of the one record in progress. They move to `spill` when there are
/// more than 64.
pub(crate) struct StreamState {
    spans: [FieldSpan; 64],
    len: usize,
    all_plain: bool,
    spilled: bool,
    spill: Vec<FieldSpan>,
}

impl Default for StreamState {
    fn default() -> StreamState {
        StreamState {
            spans: [FieldSpan::EMPTY; 64],
            len: 0,
            all_plain: true,
            spilled: false,
            spill: vec![],
        }
    }
}

impl StreamState {
    #[cold]
    fn spill_push(&mut self, span: FieldSpan) {
        if !self.spilled {
            self.spilled = true;
            self.spill.reserve(128);
            self.spill.extend_from_slice(&self.spans[..self.len]);
            self.len = 0;
        }
        self.spill.push(span);
    }
}

impl Pending for StreamState {
    const BUFFERED: bool = true;

    #[inline(always)]
    fn clear(&mut self) {
        if self.spilled {
            self.spill.clear();
            self.spilled = false;
        }
        self.len = 0;
        self.all_plain = true;
    }

    #[inline(always)]
    fn push(&mut self, span: FieldSpan) {
        self.all_plain &= span.quoting == Quoting::Plain;
        if !self.spilled && self.len < 64 {
            self.spans[self.len] = span;
            self.len += 1;
        } else {
            self.spill_push(span);
        }
    }

    #[inline]
    fn len(&self) -> usize {
        if self.spilled {
            self.spill.len()
        } else {
            self.len
        }
    }

    #[inline]
    fn all_plain(&self) -> bool {
        self.all_plain
    }

    #[inline]
    fn span(&self, i: usize) -> FieldSpan {
        if self.spilled {
            self.spill[i]
        } else {
            self.spans[i]
        }
    }
}

impl FieldSink for StreamState {
    #[inline]
    fn unescape(&self) -> bool {
        false
    }

    #[inline]
    fn on_field(&mut self, _field: &[u8], _opts: &Options, span: FieldSpan) {
        self.push(span);
    }

    #[inline]
    fn on_row(&mut self, _row: Row) {}
}

/// Emits the deferred fields.
pub(crate) fn flush<P: Pending, S: FieldSink>(
    pending: &mut P,
    sink: &mut S,
    data: &[u8],
    o: &Options,
    un: &mut Unescape,
) {
    let all_plain = pending.all_plain();
    for i in 0..pending.len() {
        let FieldSpan {
            start,
            end,
            quoting,
        } = pending.span(i);
        if all_plain {
            emit_raw(sink, data, o, start, end, Quoting::Plain);
        } else {
            emit_quoted(sink, data, o, start, end, quoting, un);
        }
    }
    pending.clear();
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Exercises inline, spill (65 fields), clear, inline and spill again.
    pub fn stream_state_spill_ok() -> bool {
        let mut st = StreamState::default();
        for i in 0..65 {
            let quoting = if i == 64 {
                Quoting::Quoted
            } else {
                Quoting::Plain
            };
            st.push(FieldSpan {
                start: i,
                end: i + 1,
                quoting,
            });
        }
        if !st.spilled || st.spill.len() != 65 || st.all_plain {
            return false;
        }
        st.clear();
        if st.spilled || st.len != 0 || !st.spill.is_empty() || !st.all_plain {
            return false;
        }
        st.push(FieldSpan::plain(10, 12));
        st.push(FieldSpan::plain(13, 15));
        if st.spilled || st.len != 2 || !st.spill.is_empty() {
            return false;
        }
        for i in 2..65 {
            st.push(FieldSpan::plain(i * 10, i * 10 + 1));
        }
        st.spilled
            && st.spill.len() == 65
            && st.span(0) == FieldSpan::plain(10, 12)
            && st.span(64) == FieldSpan::plain(640, 641)
    }
}
