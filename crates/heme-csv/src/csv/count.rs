//! Counting records, and noting where every n-th one starts, from masks alone.
use crate::cursor::Cursor;
use crate::grammar::{can_probe, count_newlines, is_bad_opts, line_at, row_is_complete};
use crate::mode::Origin;
use crate::scan::{
    Carry, Flags, Masks, after_break, last_base, plain_quotes, quote_block, quote_faults, row_ends,
    skip_quoted,
};
use crate::simd::{M8x64, U8x64, below, prefix_xor};
use crate::types::{CountResult, NoopSink, Options, Problem, Result, find, find2};

/// Receives checkpoints. Only an index looks at single record starts, and only
/// in blocks that contain a checkpoint.
trait Checkpoints {
    const ENABLED: bool;
    fn append(&mut self, offset: usize);
}

impl Checkpoints for NoopSink {
    const ENABLED: bool = false;

    #[inline(always)]
    fn append(&mut self, _offset: usize) {}
}

impl Checkpoints for Vec<usize> {
    const ENABLED: bool = true;

    #[inline]
    fn append(&mut self, offset: usize) {
        self.push(offset);
    }
}

/// The next record to note, counted from the start of this pass.
#[derive(Clone, Copy, Default)]
struct Next {
    row: usize,
    stride: usize,
    base: usize,
}

impl Next {
    #[inline]
    fn record<I: Checkpoints>(&mut self, out: &mut I, row: usize, start: usize) {
        if I::ENABLED && row == self.row {
            out.append(self.base + start);
            self.row += self.stride;
        }
    }

    /// Notes the records that start in one block or right before it.
    #[inline]
    fn block<I: Checkpoints>(
        &mut self,
        out: &mut I,
        data: &[u8],
        base: usize,
        (lf, cr, mut ends): (u64, u64, u64),
        mut row: usize,
        mut start: usize,
    ) {
        if !I::ENABLED || self.row >= row + ends.count_ones() as usize {
            return;
        }
        while ends != 0 {
            self.record(out, row, start);
            let bit = ends.trailing_zeros() as usize;
            start = after_break(data, lf, cr, bit, base + bit);
            row += 1;
            ends &= ends - 1;
        }
    }
}

/// Counts record by record with the exact parser.
fn count_exact<I: Checkpoints>(
    data: &[u8],
    from: Origin,
    o: &Options,
    mut rows: usize,
    eof: bool,
    next: &mut Next,
    out: &mut I,
) -> Result<CountResult> {
    let mut cur = Cursor::new(from.at, from.line);
    let exact = o.exact_lines();
    while cur.at < data.len() {
        let (consumed, line) = (cur.at, cur.line);
        match cur.scan_row(data, &exact, &mut NoopSink) {
            Ok(None) => break,
            Err(e) if eof || e.problem != Problem::UnclosedQuote => return Err(e),
            Ok(Some(_)) if row_is_complete(data, cur.at, o, eof) => {
                next.record(out, rows, consumed);
                rows += 1;
            }
            _ => {
                return Ok(CountResult {
                    consumed,
                    rows,
                    line,
                });
            }
        }
    }
    Ok(CountResult {
        consumed: cur.at,
        rows,
        line: cur.line,
    })
}

/// Counts regular records with quotes. It keeps only the last block with a
/// record end, and works out positions once per burst, which is as long as no
/// field can break a limit. With `CAPPED` it stops before `max_rows`.
fn count_quoted<const LINES: bool, const CR: bool, const CAPPED: bool>(
    data: &[u8],
    from: Origin,
    last: usize,
    o: &Options,
    limit: usize,
    max_rows: usize,
) -> (Origin, usize) {
    let mut done = (from, 0);
    if data.len() < 64 {
        return done;
    }
    let last = last.min(data.len() - 64);
    let (mut base, mut lines) = (from.at, from.line);
    let (mut inside, mut sep, mut close, mut row_cr, mut any_cr) = (0u64, 1, 0, 0, 0);
    while base <= last && done.0.at <= last {
        let burst = last_base(done.0.at, last, limit - 128);
        if base > burst {
            break;
        }
        // Base, record ends, LFs, CRs, all breaks, and lines before the block.
        let mut end = (0, 0u64, 0, 0, 0u64, 0);
        let mut bailed = false;
        while base <= burst {
            let v = U8x64::load(data, base);
            let cr = v.eq(b'\r');
            if !CR && cr.any() {
                bailed = true;
                break;
            }
            let (q, lf) = (v.eq(o.quote).bitmask(), v.eq(b'\n').bitmask());
            let delim = v.eq(o.delimiter).bitmask();
            let cr = if CR { cr.bitmask() } else { 0 };
            let quoted = prefix_xor(q) ^ inside;
            let (real_lf, real_cr) = (lf & !quoted, cr & !quoted);
            let seps = delim & !quoted | real_lf | real_cr;
            let closes = q & !quoted;
            if quote_faults(q & quoted, seps, sep, closes << 1 | close) != 0 {
                bailed = true;
                break;
            }
            let ends = if CR {
                row_ends(real_lf, real_cr, row_cr)
            } else {
                real_lf
            };
            let add = ends.count_ones() as usize;
            if CAPPED && add > max_rows - done.1 {
                bailed = true;
                break;
            }
            done.1 += add;
            let breaks = match (LINES, CR) {
                (false, _) => 0,
                (true, false) => lf,
                (true, true) => row_ends(lf, cr, any_cr),
            };
            if ends != 0 {
                end = (base, ends, real_lf, real_cr, breaks, lines);
            }
            lines += breaks.count_ones() as usize;
            inside = 0u64.wrapping_sub(quoted >> 63);
            (sep, close) = (seps >> 63, closes >> 63);
            (row_cr, any_cr) = (real_cr >> 63, cr >> 63);
            base += 64;
        }
        let (at, ends, lf, cr, breaks, before) = end;
        if ends == 0 {
            break;
        }
        let top = 63 - ends.leading_zeros() as usize;
        done.0.at = after_break(data, lf, cr, top, at + top);
        if LINES {
            done.0.line = before + (breaks & below(top + 1)).count_ones() as usize;
        }
        if bailed {
            break;
        }
    }
    done
}

#[inline(always)]
fn top_bit(m: u64) -> usize {
    63 - m.leading_zeros() as usize
}

/// Counts from `from` on. Blocks without quotes only need their line breaks.
fn count_core<I: Checkpoints, const LINES: bool>(
    data: &[u8],
    from: Origin,
    o: &Options,
    eof: bool,
    next: &mut Next,
    out: &mut I,
) -> Result<CountResult> {
    if from.at >= data.len() {
        return Ok(CountResult {
            consumed: from.at,
            rows: 0,
            line: from.line,
        });
    }
    let left = data.len() - from.at;
    if is_bad_opts(left, o) || !eof && left < 65 {
        return count_exact(data, from, o, 0, eof, next, out);
    }
    let (max_field, max_fields) = (o.max_field_bytes, o.max_fields_per_row);
    let field_limit = max_field - 64;
    let last = data.len() - if eof { 64 } else { 65 };
    let mut base = from.at;
    // Where the current record and field start, how many bytes since then may
    // be separators, and the lines of both.
    let (mut row, mut field, mut fields) = (from.at, from.at, 0);
    let (mut row_line, mut lines) = (from.line, from.line);
    let mut rows = 0;
    let mut known = from;
    let (mut carry, mut flags) = (Carry::Closed, Flags::START);
    let (mut clean, mut saw_quote) = (false, false);
    let limit = max_field.min(max_fields);
    if (!I::ENABLED || next.row > 0) && limit > 128 && base <= last {
        let sniff = data.len().min(base + 512);
        if find(data, base, sniff, o.quote) < sniff {
            saw_quote = true;
            let max = if I::ENABLED { next.row } else { usize::MAX };
            let start = Origin {
                at: base,
                line: row_line,
            };
            let (to, add) = match (find(data, base, sniff, b'\r') < sniff, I::ENABLED) {
                (true, true) => count_quoted::<LINES, true, true>(data, start, last, o, limit, max),
                (true, false) => {
                    count_quoted::<LINES, true, false>(data, start, last, o, limit, max)
                }
                (false, true) => {
                    count_quoted::<LINES, false, true>(data, start, last, o, limit, max)
                }
                (false, false) => {
                    count_quoted::<LINES, false, false>(data, start, last, o, limit, max)
                }
            };
            if add > 0 {
                (base, row, field, rows) = (to.at, to.at, to.at, add);
                (row_line, lines) = (to.line, to.line);
            }
        }
    }
    while base <= last {
        let no_cr = flags.cr | flags.any_cr == 0;
        // 256 bytes without quotes or CRs, tried only after such a block.
        if clean
            && carry == Carry::Closed
            && no_cr
            && base + 256 <= last + 1
            && max_fields > 256
            && fields < max_fields - 256
            && max_field > 320
            && base - field <= max_field - 320
        {
            let v: [U8x64; 4] = std::array::from_fn(|i| U8x64::load(data, base + 64 * i));
            let odd = |v: U8x64| v.eq(o.quote) | v.eq(b'\r');
            let lf: [M8x64; 4] = v.map(|v| v.eq(b'\n'));
            if !(odd(v[0]) | odd(v[1]) | odd(v[2]) | odd(v[3])).any() {
                let add = lf.iter().map(|m| m.count()).sum::<usize>();
                if !I::ENABLED || next.row >= rows + add {
                    flags = Flags::NONE;
                    if add != 0 {
                        rows += add;
                        lines += add;
                        row_line = lines;
                        let found = |i: &usize| lf[*i].any();
                        let i = (0..4).rev().find(found).expect("some line break");
                        row = base + 64 * i + top_bit(lf[i].bitmask()) + 1;
                        field = row;
                        fields = base + 256 - row;
                    } else {
                        fields += 256;
                    }
                    let end = data[base + 255];
                    flags.sep = u64::from(end == b'\n' || end == o.delimiter);
                    base += 256;
                    continue;
                }
            }
            clean = false;
        }
        if carry == Carry::Inside && field + 64 <= base && base - field <= field_limit {
            let to = last_base(field, last, field_limit);
            let (at, add, cr) = skip_quoted::<LINES>(data, base, to, o.quote, flags.any_cr);
            if at != base {
                lines += add;
                flags = Flags {
                    any_cr: cr,
                    ..Flags::NONE
                };
                base = at;
                if base > last {
                    break;
                }
            }
        }
        if I::ENABLED
            && saw_quote
            && !clean
            && carry == Carry::Closed
            && row == base
            && flags.cr | flags.any_cr == 0
            && limit > 128
            && next.row >= rows + 16
        {
            // Up to the next checkpoint, nothing has to be noted.
            let start = Origin {
                at: base,
                line: row_line,
            };
            let max = next.row - rows;
            let (to, add) = count_quoted::<LINES, false, true>(data, start, last, o, limit, max);
            if add > 0 {
                (base, row, field) = (to.at, to.at, to.at);
                rows += add;
                (row_line, lines) = (to.line, to.line);
                continue;
            }
        }
        let v = U8x64::load(data, base);
        let (qv, crv) = (v.eq(o.quote), v.eq(b'\r'));
        let roomy = max_fields > 64 && fields < max_fields - 64 && base - field <= field_limit;
        let lf = v.eq(b'\n').bitmask();
        if carry == Carry::Closed && flags.cr | flags.any_cr == 0 && roomy && !(qv | crv).any() {
            if lf != 0 {
                next.block(out, data, base, (lf, 0, lf), rows, row);
                let add = lf.count_ones() as usize;
                rows += add;
                lines += add;
                row_line = lines;
                let top = top_bit(lf);
                row = base + top + 1;
                field = row;
                fields = 63 - top;
            } else {
                fields += 64;
            }
            let end = data[base + 63];
            flags = Flags {
                sep: u64::from(end == b'\n' || end == o.delimiter),
                ..Flags::NONE
            };
            clean = true;
            base += 64;
            continue;
        }
        clean = false;
        let m = Masks {
            delim: v.eq(o.delimiter).bitmask(),
            quote: qv.bitmask(),
            lf,
            cr: crv.bitmask(),
        };
        saw_quote |= m.quote != 0;
        let (mut delim, mut real_lf, mut cr) = (m.delim, m.lf, m.cr);
        let (mut bad, mut after) = (0, Carry::Closed);
        let seps = delim | lf | cr;
        if carry != Carry::Closed || !plain_quotes(m.quote, seps, flags.sep, o.strict_quotes) {
            let b = quote_block(m, carry);
            (delim, real_lf, cr, after) = (b.delim, b.lf, b.cr, b.next);
            bad = quote_faults(b.open, b.sep, flags.sep, b.after_close);
        }
        if bad == 0 && m.cr == 0 && flags.cr | flags.any_cr == 0 && roomy {
            let seps = delim | real_lf;
            let before = lines;
            lines += lf.count_ones() as usize;
            if real_lf != 0 {
                next.block(out, data, base, (real_lf, 0, real_lf), rows, row);
                rows += real_lf.count_ones() as usize;
                let top = top_bit(real_lf);
                row_line = before + (lf & below(top + 1)).count_ones() as usize;
                row = base + top + 1;
                fields = 63 - top;
            } else {
                fields += 64;
            }
            if seps != 0 {
                field = base;
            }
            carry = after;
            flags = Flags {
                sep: seps >> 63,
                ..Flags::NONE
            };
            base += 64;
            continue;
        }
        let count = delim.count_ones() as usize;
        let over = base > field && base - field > field_limit || fields + count >= max_fields;
        if bad != 0 || over {
            let line = if LINES {
                row_line
            } else {
                line_at(data, known.at, known.line, row)
            };
            let mut cur = Cursor::new(row, line);
            let stopped = CountResult {
                consumed: row,
                rows,
                line: row_line,
            };
            let r = match cur.scan_row(data, &o.exact_lines(), &mut NoopSink) {
                Ok(Some(r)) if row_is_complete(data, r.next, o, eof) => r,
                Err(e) if eof || e.problem != Problem::UnclosedQuote => return Err(e),
                _ => return Ok(stopped),
            };
            next.record(out, rows, row);
            rows += 1;
            row = r.next;
            known = Origin {
                at: r.next,
                line: r.line,
            };
            if LINES {
                (row_line, lines) = (r.line, r.line);
            }
            (field, fields, base) = (r.next, 0, r.next);
            (carry, flags) = (Carry::Closed, Flags::START);
            continue;
        }
        let seps = delim | real_lf | cr;
        let ends = row_ends(real_lf, cr, flags.cr);
        let breaks = row_ends(lf, m.cr, flags.any_cr);
        let before = lines;
        lines += breaks.count_ones() as usize;
        if ends != 0 {
            next.block(out, data, base, (real_lf, cr, ends), rows, row);
            rows += ends.count_ones() as usize;
            let top = top_bit(ends);
            row_line = before + (breaks & below(top + 1)).count_ones() as usize;
            row = after_break(data, real_lf, cr, top, base + top);
            fields = (delim & (u64::MAX << top)).count_ones() as usize;
        } else {
            fields += count;
        }
        if seps != 0 {
            field = base + top_bit(seps) + 1;
        }
        carry = after;
        flags = Flags {
            sep: seps >> 63,
            cr: cr >> 63,
            any_cr: m.cr >> 63,
            ..Flags::NONE
        };
        base += 64;
    }
    if I::ENABLED || !eof {
        let at = Origin {
            at: row,
            line: row_line,
        };
        return count_exact(data, at, o, rows, eof, next, out);
    }
    count_tail::<LINES>(
        data,
        o,
        known,
        Tail {
            base,
            row,
            field,
            fields,
            rows,
            row_line,
            lines,
            carry,
            flags,
        },
    )
}

/// The state of `count_core` in front of the last partial block.
struct Tail {
    base: usize,
    row: usize,
    field: usize,
    fields: usize,
    rows: usize,
    row_line: usize,
    lines: usize,
    carry: Carry,
    flags: Flags,
}

fn count_tail<const LINES: bool>(
    data: &[u8],
    o: &Options,
    known: Origin,
    t: Tail,
) -> Result<CountResult> {
    let len = data.len();
    let exact = || {
        let line = if LINES {
            t.row_line
        } else {
            line_at(data, known.at, known.line, t.row)
        };
        let (from, mut next) = (Origin { at: t.row, line }, Next::default());
        count_exact(data, from, o, t.rows, true, &mut next, &mut NoopSink)
    };
    let rest = len - t.base;
    let field_limit = o.max_field_bytes - 64;
    let mut block = [0; 64];
    block[..rest].copy_from_slice(&data[t.base..]);
    let m = Masks::of(U8x64::load(&block, 0), o.delimiter, o.quote);
    let live = below(rest);
    let m = Masks {
        delim: m.delim & live,
        quote: m.quote & live,
        lf: m.lf & live,
        cr: m.cr & live,
    };
    let b = quote_block(m, t.carry);
    let bad = quote_faults(b.open, b.sep, t.flags.sep, b.after_close & live) != 0;
    let long = t.base > t.field && t.base - t.field > field_limit
        || rest == 0 && t.row < len && len - t.field > o.max_field_bytes;
    let wide = t.fields + b.delim.count_ones() as usize >= o.max_fields_per_row;
    if bad || b.next == Carry::Inside || long || wide && rest > 0 {
        return exact();
    }
    let ends = row_ends(b.lf, b.cr, t.flags.cr);
    let mut rows = t.rows + ends.count_ones() as usize;
    let breaks = row_ends(m.lf, m.cr, t.flags.any_cr);
    let lines = t.lines + breaks.count_ones() as usize;
    let mut row = t.row;
    if ends != 0 {
        let top = top_bit(ends);
        row = after_break(data, b.lf, b.cr, top, t.base + top);
    }
    rows += usize::from(row < len);
    Ok(CountResult {
        consumed: len,
        rows,
        line: lines,
    })
}

/// Notes in `offsets` where every record starts whose number, counted from
/// `row_base`, is a multiple of `stride`. Offsets are relative to `abs_base`.
/// Without `eof`, it stops before a record that may be split.
#[expect(clippy::too_many_arguments, reason = "the interface of pkg/csv")]
pub fn index_rows_prefix(
    data: &[u8],
    at: usize,
    line: usize,
    o: &Options,
    eof: bool,
    stride: usize,
    row_base: usize,
    abs_base: usize,
    offsets: &mut Vec<usize>,
) -> Result<CountResult> {
    if stride == 0 || at >= data.len() {
        return Ok(CountResult {
            consumed: at,
            rows: 0,
            line,
        });
    }
    let mut next = Next {
        row: (stride - row_base % stride) % stride,
        stride,
        base: abs_base,
    };
    count_core::<_, true>(data, Origin { at, line }, o, eof, &mut next, offsets)
}

/// Counts complete records from `at` on. Without `eof`, it stops before a
/// record that may be split.
pub fn count_rows_prefix(
    data: &[u8],
    at: usize,
    line: usize,
    o: &Options,
    eof: bool,
) -> Result<CountResult> {
    count_only::<true>(data, at, line, o, eof)
}

#[inline]
pub(crate) fn count_only<const LINES: bool>(
    data: &[u8],
    at: usize,
    line: usize,
    o: &Options,
    eof: bool,
) -> Result<CountResult> {
    let mut next = Next::default();
    count_core::<_, LINES>(data, Origin { at, line }, o, eof, &mut next, &mut NoopSink)
}

/// How many records `data` holds. Quoted line breaks end none.
pub fn count_rows(data: &[u8], o: &Options) -> Result<usize> {
    let n = data.len();
    if n == 0 {
        return Ok(0);
    }
    let rest = |cut, rows| Ok(rows + count_only::<false>(data, cut, 1 + rows, o, true)?.rows);
    if can_probe(o) && n < 256 {
        if n <= o.max_field_bytes && n < o.max_fields_per_row {
            let plain = plain_count::<false>(data, o.quote);
            if plain.whole {
                return Ok(plain.rows + usize::from(data[n - 1] != b'\n'));
            }
            return rest(plain.cut, plain.rows);
        }
    } else if can_probe(o) && find(data, 0, 256, o.quote) == 256 {
        let has_cr = find(data, 0, 256, b'\r') < 256;
        let end = bounded_end(data, o, has_cr);
        if end > 0 {
            let plain = plain_prefix(&data[..end], o.quote, has_cr);
            if plain.cut == n {
                return Ok(plain.rows);
            }
            return rest(plain.cut, plain.rows);
        }
    }
    rest(0, 0)
}

/// The end of the last line in `data`, if one ends after `floor`.
pub(crate) fn last_line(data: &[u8], floor: usize) -> Option<usize> {
    memchr::memrchr(b'\n', &data[floor..]).map(|p| floor + p + 1)
}

/// The longest prefix of whole lines in which no record can break a limit: a
/// record of N bytes has at most N fields, each shorter than N. 0 if unsure.
#[inline]
pub(crate) fn bounded_end(data: &[u8], o: &Options, allow_cr: bool) -> usize {
    if data.is_empty() || !can_probe(o) {
        return 0;
    }
    let limit = o.max_fields_per_row.min(o.max_field_bytes);
    if data.len() > limit {
        // One LF in every half of the limit is enough: a record that touches
        // two tiles is no longer than both.
        let step = limit / 2;
        if step < 64
            || data
                .chunks_exact(step)
                .any(|tile| memchr::memchr(b'\n', tile).is_none())
        {
            return 0;
        }
    }
    let Some(end) = last_line(data, 0) else {
        return 0;
    };
    // Strict quotes and split CRLFs in the rest must not wait.
    let bad = |b: u8| b == o.quote || !allow_cr && b == b'\r';
    if data[end..].iter().any(|b| bad(*b)) {
        0
    } else {
        end
    }
}

/// How far a pass without quotes got: `rows` records end at `cut`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PlainCount {
    pub cut: usize,
    pub rows: usize,
    pub whole: bool,
}

pub(crate) fn plain_prefix(data: &[u8], quote: u8, has_cr: bool) -> PlainCount {
    if has_cr {
        plain_count::<true>(data, quote)
    } else {
        plain_count::<false>(data, quote)
    }
}

/// Counts lines up to the first quote, or CR unless `CR`, 256 bytes at a time.
pub(crate) fn plain_count<const CR: bool>(data: &[u8], quote: u8) -> PlainCount {
    let (n, mut at, mut rows, mut prev_cr) = (data.len(), 0, 0, 0);
    let bail = |at: usize, rows: usize| {
        let cut = last_line(&data[..at], 0).unwrap_or(0);
        PlainCount {
            cut,
            rows: rows - if CR { count_newlines(data, cut, at) } else { 0 },
            whole: false,
        }
    };
    let odd = |v: U8x64| {
        if CR {
            v.eq(quote)
        } else {
            v.eq(quote) | v.eq(b'\r')
        }
    };
    let count = |v: U8x64, prev_cr: &mut u64| {
        if !CR {
            return v.eq(b'\n').count();
        }
        let cr = v.eq(b'\r').bitmask();
        let ends = row_ends(v.eq(b'\n').bitmask(), cr, *prev_cr);
        *prev_cr = cr >> 63;
        ends.count_ones() as usize
    };
    while at + 256 <= n {
        let v: [U8x64; 4] = std::array::from_fn(|i| U8x64::load(data, at + 64 * i));
        if (odd(v[0]) | odd(v[1]) | odd(v[2]) | odd(v[3])).any() {
            return bail(at, rows);
        }
        rows += v.into_iter().map(|v| count(v, &mut prev_cr)).sum::<usize>();
        at += 256;
    }
    while at + 64 <= n {
        let v = U8x64::load(data, at);
        if odd(v).any() {
            return bail(at, rows);
        }
        rows += count(v, &mut prev_cr);
        at += 64;
    }
    while at < n {
        let b = data[at];
        if b == quote || !CR && b == b'\r' {
            return bail(at, rows);
        }
        rows += usize::from(b == b'\r' || b == b'\n' && prev_cr == 0);
        prev_cr = u64::from(b == b'\r');
        at += 1;
    }
    PlainCount {
        cut: n,
        rows,
        whole: true,
    }
}

/// Which plain pass fits all of `data`, if any.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PlainKind {
    No,
    Lf,
    Cr,
}

#[inline]
pub(crate) fn plain_kind(data: &[u8], o: &Options) -> PlainKind {
    let n = data.len();
    let sniff = n.min(256);
    if n == 0 || !can_probe(o) || find(data, 0, sniff, o.quote) < sniff {
        return PlainKind::No;
    }
    let has_cr = find(data, 0, sniff, b'\r') < sniff;
    let kind = if has_cr { PlainKind::Cr } else { PlainKind::Lf };
    let ok = if n <= 256 {
        n <= o.max_field_bytes && n < o.max_fields_per_row
    } else {
        let end = bounded_end(data, o, has_cr);
        end > 0 && is_plain(data, sniff, end, o.quote, has_cr)
    };
    if ok { kind } else { PlainKind::No }
}

/// Whether `data[from..end]` has no quotes, and no CRs unless `allow_cr`.
#[inline]
pub(crate) fn is_plain(data: &[u8], from: usize, end: usize, quote: u8, allow_cr: bool) -> bool {
    from >= end
        || if allow_cr {
            find(data, from, end, quote) == end
        } else {
            find2(data, from, end, quote, b'\r') == end
        }
}
