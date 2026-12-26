//! Writing fields and records with as few quotes as possible.
use crate::record::OwnedRecord;
use crate::simd::{V16, V64};
use crate::types::{FieldSpan, Options, Quoting, find};

/// The first byte of `field` that asks for quotes, or its length.
#[inline(always)]
pub(crate) fn find_quote_need(field: &[u8], delim: u8, quote: u8) -> usize {
    let n = field.len();
    let special = |b: u8| b == delim || b == quote || b == b'\n' || b == b'\r';
    if n < 16 {
        return field.iter().position(|b| special(*b)).unwrap_or(n);
    }
    let mut at = 0;
    while at + 64 <= n {
        let v = V64::load(field, at);
        let hits = v.eq(delim) | v.eq(quote) | v.eq(b'\n') | v.eq(b'\r');
        if hits.any() {
            return at + hits.bits().trailing_zeros() as usize;
        }
        at += 64;
    }
    while at < n {
        // The last load overlaps what was already seen.
        let from = at.min(n - 16);
        let v = V16::load(field, from);
        let hits = v.eq(delim) | v.eq(quote) | v.eq(b'\n') | v.eq(b'\r');
        if hits != 0 {
            return from + hits.trailing_zeros() as usize;
        }
        at = from + 16;
    }
    n
}

/// Whether a field contains a delimiter, quote or line break.
#[inline]
pub fn needs_quotes(field: &[u8], o: &Options) -> bool {
    find_quote_need(field, o.delimiter, o.quote) < field.len()
}

/// Writes `field` in quotes. Nothing before `from` needs doubling.
fn write_quoted(out: &mut Vec<u8>, field: &[u8], mut from: usize, quote: u8) {
    let n = field.len();
    out.reserve(n + 2);
    out.push(quote);
    let mut at = 0;
    loop {
        let stop = find(field, from, n, quote);
        out.extend_from_slice(&field[at..stop]);
        out.push(quote);
        if stop == n {
            return;
        }
        out.push(quote);
        at = stop + 1;
        from = at;
    }
}

/// Appends one decoded field.
#[inline]
pub fn write_field(out: &mut Vec<u8>, field: &[u8], o: &Options) {
    let first = find_quote_need(field, o.delimiter, o.quote);
    if first == field.len() {
        out.extend_from_slice(field);
    } else {
        write_quoted(out, field, first, o.quote);
    }
}

/// Appends a parsed span with the same quote byte.
pub fn write_span(out: &mut Vec<u8>, data: &[u8], span: FieldSpan, o: &Options) {
    let field = span.slice(data);
    if span.quoting == Quoting::Escaped && !field.is_empty() {
        // The quotes inside are doubled already.
        out.push(o.quote);
        out.extend_from_slice(field);
        out.push(o.quote);
    } else {
        write_field(out, field, o);
    }
}

/// The delimiter that separates adjacent `bounds`, if they are one run of
/// `data`. A single field has none, which `Some(None)` says.
fn run_delim(data: &[u8], bounds: impl Iterator<Item = (usize, usize)>) -> Option<Option<u8>> {
    let (mut delim, mut end) = (None, None);
    for (lo, hi) in bounds {
        if lo > hi || hi > data.len() {
            return None;
        }
        if let Some(end) = end {
            if lo != end + 1 || delim.is_some_and(|d| d != data[end]) {
                return None;
            }
            delim = Some(data[end]);
        }
        end = Some(hi);
    }
    Some(delim)
}

/// Copies a run of plain fields in one go, translating the delimiter. False if
/// a field would need quotes.
fn write_run(out: &mut Vec<u8>, run: &[u8], from: Option<u8>, delims: usize, o: &Options) -> bool {
    let (delim, quote) = (o.delimiter, o.quote);
    let from = from.unwrap_or(delim);
    let same = from == delim;
    let breaks = |b: u8| b == quote || b == b'\n' || b == b'\r';
    if !same && (run.len() > 64 || breaks(from)) {
        return false;
    }
    let clean = |b: u8| !breaks(b) && (same || b != delim);
    let (mut at, mut found) = (0, 0);
    while at + 64 <= run.len() {
        let v = V64::load(run, at);
        let mut bad = v.eq(quote) | v.eq(b'\n') | v.eq(b'\r');
        if !same {
            bad = bad | v.eq(delim);
        }
        if bad.any() {
            return false;
        }
        found += v.eq(from).count();
        at += 64;
    }
    if !run[at..].iter().all(|b| clean(*b)) {
        return false;
    }
    found += run[at..].iter().filter(|b| **b == from).count();
    if found != delims {
        return false;
    }
    let start = out.len();
    out.extend_from_slice(run);
    if !same {
        let copy = out[start..].iter_mut();
        copy.filter(|b| **b == from).for_each(|b| *b = delim);
    }
    out.push(b'\n');
    true
}

/// Appends a borrowed record. A single empty field becomes two quotes, unlike a
/// blank line.
pub fn write_row(out: &mut Vec<u8>, data: &[u8], spans: &[FieldSpan], o: &Options) {
    match spans {
        [] => return out.push(b'\n'),
        [one] if one.slice(data).is_empty() => {
            return out.extend_from_slice(&[o.quote, o.quote, b'\n']);
        }
        _ => {}
    }
    if spans.iter().all(|s| s.quoting == Quoting::Plain)
        && let Some(delim) = run_delim(data, spans.iter().map(|s| (s.start, s.end)))
    {
        let run = &data[spans[0].start..spans[spans.len() - 1].end];
        if write_run(out, run, delim, spans.len() - 1, o) {
            return;
        }
    }
    for (i, span) in spans.iter().enumerate() {
        if i > 0 {
            out.push(o.delimiter);
        }
        write_span(out, data, *span, o);
    }
    out.push(b'\n');
}

/// Appends a decoded record, which may have come from another dialect.
pub fn write_record(out: &mut Vec<u8>, rec: &OwnedRecord, o: &Options) {
    if rec.is_empty() {
        return out.push(b'\n');
    }
    if rec.len() == 1 && rec.byte_len() == 0 {
        return out.extend_from_slice(&[o.quote, o.quote, b'\n']);
    }
    if rec.clean == Some((o.delimiter, o.quote)) {
        out.extend_from_slice(rec.raw());
        return out.push(b'\n');
    }
    let (data, bounds) = (rec.bytes(), rec.bounds());
    if let Some(delim) = run_delim(data, bounds.iter().copied()) {
        let run = &data[bounds[0].0..bounds[bounds.len() - 1].1];
        if write_run(out, run, delim, bounds.len() - 1, o) {
            return;
        }
    }
    for i in 0..rec.len() {
        if i > 0 {
            out.push(o.delimiter);
        }
        write_field(out, rec.field(i), o);
    }
    out.push(b'\n');
}
