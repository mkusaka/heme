use crate::*;

// The executor: a direct, batch-free table and index scan (no VDBE opcode per row),
// three-valued logic, SQLite affinity, and streaming aggregation into one small map.
/// A table bound for execution: its columns (as views) and rowid-alias column.
#[derive(Clone, Copy, Debug)]
pub struct TableRef<'a> {
    pub cols: &'a [ColSpec],
    pub rowid_alias: Option<u32>,
    pub root: u32,
    pub without_rowid: bool,
    pub generated: Option<&'a [GenExpr]>,
}

#[derive(Debug)]
pub struct Acc {
    pub results: Results,
    pub buckets: Buckets,
    pub tmp: Bytes,
    pub num: Bytes,
    pub overflow: OverflowReader,
    pub seen: u64,
    pub visible: u64,
    pub stopped: bool,
    pub tvf_retained: u64,
    pub tvf_cache: Vec<Option<Relation>>,
    pub header: bool,
}

pub fn accumulator_with_key(q: &Query, header: bool, hash_key: SipKey) -> Acc {
    Acc {
        header,
        results: Results {
            rows: Vec::new(),
            distinct: SecureMap::with_key(hash_key),
            cap: topk_cap(q),
            win: WinBuf {
                hash_key,
                rows: Vec::new(),
                bytes: Bytes::new(),
                types: Vec::new(),
                offs: Vec::new(),
                vals: Vec::new(),
                aggs: Vec::new(),
                retained: 0,
                peak: 0,
            },
            row_errs: Vec::new(),
            poison_errs: Vec::new(),
            retained: 0,
            skipped: 0,
            peak: 0,
            key_buf: Bytes::new(),
            alias_ready: 0,
            alias_all: false,
            order_aliases: Vec::new(),
            order_colls: Vec::new(),
            col_mult: Vec::new(),
        },
        buckets: new_buckets_with_key(hash_key),
        tmp: Bytes::new(),
        num: Bytes::new(),
        overflow: OverflowReader {
            next: 0,
            head: 0,
            through: 0,
            jumps: Vec::new(),
            run: 0,
            pos: 0,
            end: 0,
            total: 0,
            page: Bytes::new(),
        },
        seen: 0,
        visible: 0,
        stopped: false,
        tvf_retained: 0,
        tvf_cache: Vec::new(),
    }
}

pub fn accumulator(q: &Query, header: bool) -> Acc {
    accumulator_with_key(q, header, default_hash_key())
}

/// One overflow walk at a time. pos is the earliest resumable byte,
/// end is the logical end of the current page. A rewind keeps its buffer.
#[derive(Debug)]
pub struct OverflowReader {
    pub next: u32,
    pub head: u32,
    pub through: u64,
    pub jumps: Vec<u32>,
    pub run: i32,
    pub pos: u64,
    pub end: u64,
    pub total: u64,
    pub page: Bytes,
}

pub fn overflow_reader_start(tail: RowTail) -> OverflowReader {
    let mut reader = OverflowReader {
        next: 0,
        head: 0,
        through: 0,
        jumps: Vec::new(),
        run: 0,
        pos: 0,
        end: 0,
        total: 0,
        page: Bytes::new(),
    };
    reader.restart(tail);
    reader
}

impl OverflowReader {
    pub fn restart(&mut self, tail: RowTail) {
        self.next = tail.first;
        self.run = 0;
        self.head = 0;
        self.jumps.clear();
        self.pos = tail.local;
        self.end = tail.local;
        self.total = tail.total;
        self.through = tail.local;
    }
}

/// Only positions reached by following actual links are seekable. Keep
/// a consecutive run implicitly, then at most 2 KiB of real page numbers.
pub fn overflow_reader_seek(c: &mut OverflowReader, tail: RowTail, usable: u64, at: u64) {
    if at >= c.pos && (at < c.end || c.through <= c.end) {
        return;
    }
    let width = usable - 4;
    let skip = (at.min(c.through) - tail.local) / width;
    let packed = (c.through - tail.local) / width - c.jumps.len() as u64;
    c.next = if skip > packed {
        c.jumps[(skip - packed - 1) as usize]
    } else {
        tail.first + skip as u32
    };
    c.run = 0;
    c.pos = tail.local + skip * width;
    c.end = c.pos;
}

impl OverflowReader {
    /// Each link resolves the current version; only the one page
    /// copy escapes into the reader for the next range call.
    pub fn advance(&mut self, p: &mut Pager) -> Result<(), Error> {
        let u = usable(p);
        if self.end >= self.total || self.next < 2 || self.total > reachable_pages(p) * u {
            return Err(Error::Corrupt);
        }
        let current = self.next;
        let _ = page_into(p, current, &mut self.page)?;
        self.pos = self.end;
        self.end += u - 4;
        if self.end > self.total {
            self.end = self.total;
        }
        self.next = be32(&self.page, 0)?;
        if self.next == current || (self.end == self.total) != (self.next == 0) {
            return Err(Error::Corrupt);
        }
        // Only follow a physical trend after two real links in the same
        // direction. The links themselves always come from validated pages.
        if self.next > current && self.next - current <= 2 {
            self.run = if self.run > 0 { 2 } else { 1 };
        } else if current > self.next && current - self.next <= 2 {
            self.run = if self.run < 0 { -2 } else { -1 };
        } else {
            self.run = 0;
        }
        if self.head != 0 && self.pos == self.through && self.next != 0 {
            if self.jumps.is_empty() && self.next > current && self.next - current == 1 {
                self.through = self.end;
            } else if self.jumps.len() < 512 {
                self.jumps.push(self.next);
                self.through = self.end;
            }
        };
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub enum RangeFormat {
    Raw,
    Text,
}

/// A NUL clips the rendered TEXT, not the selected on-disk value.
/// Follow the rest of this field's links without staging its hidden bytes.
pub fn overflow_reader_validate_to(
    c: &mut OverflowReader,
    p: &mut Pager,
    to: u64,
) -> Result<(), Error> {
    if to > c.total {
        return Err(Error::Corrupt);
    }
    while c.end < to {
        c.advance(p)?;
    }
    Ok(())
}

impl OverflowReader {
    /// A wide field preceding a small one costs reads of its links, not a copy of
    /// all its payload. The same cursor serves header assembly, filters and output.
    #[inline]
    pub fn for_each_range(
        &mut self,
        p: &mut Pager,
        from: u64,
        to: u64,
        format: RangeFormat,
        mut on_chunk: impl FnMut(&[u8]) -> Result<(), Error>,
    ) -> Result<(), Error> {
        if from < self.pos || to > self.total || from > to {
            return Err(Error::Corrupt);
        }
        let mut at = from;
        while at < to {
            while self.end <= at {
                self.advance(p)?;
            }
            let hi: u64 = if to < self.end { to } else { self.end };
            let start = 4 + at - self.pos;
            let stop = 4 + hi - self.pos;
            let data = &self.page[start as usize..stop as usize];
            let chunk = if matches!(format, RangeFormat::Text) {
                until_nul(data)
            } else {
                data
            };
            on_chunk(chunk)?;
            if chunk.len() < data.len() {
                overflow_reader_validate_to(self, p, to)?;
                return Ok(());
            }
            at = hi;
        }
        Ok(())
    }
}

pub fn overflow_reader_range(
    c: &mut OverflowReader,
    p: &mut Pager,
    from: u64,
    to: u64,
    format: RangeFormat,
    out: &mut Bytes,
) -> Result<(), Error> {
    c.for_each_range(p, from, to, format, |chunk| {
        out.push_bytes(chunk);
        Ok(())
    })
}

/// Render a projected field from the local prefix and the row's overflow walk.
pub fn push_span(
    p: &mut Pager,
    buf: Buf<'_>,
    tail: RowTail,
    reader: &mut OverflowReader,
    scratch: &mut Bytes,
    serial: u64,
    start: u64,
    width: u64,
    aff: Affinity,
    out: &mut Output,
) -> Result<(), Error> {
    let end: u64 = start + width;
    let head: u64 = if tail.avail < end { tail.avail } else { end };
    // a value that starts past the assembled prefix skips straight into the chain
    let from: u64 = if start > head { start } else { head };
    if from < end {
        overflow_reader_seek(reader, tail, usable(p), from);
    }
    if serial < SERIAL_BLOB {
        // a number is eight bytes at most: read exactly those, never the chain around it
        scratch.clear();
        if start < from {
            scratch.push_bytes(&buf.row[start as usize..from as usize]);
        }
        if from < end {
            overflow_reader_range(reader, p, from, end, RangeFormat::Raw, scratch)?;
        }
        // the declared REAL affinity `eval_expr` applies: an integer serial on disk is a
        // REAL value in a REAL column, so it prints `5.0`, never `5`
        let v = real_affinity(val_from_serial(scratch, serial, 0)?, aff);
        let at = out.buf.len() as u64;
        push_val(
            v,
            Buf {
                row: scratch,
                lits: buf.lits,
                agg: buf.agg,
            },
            &mut out.buf,
        );
        out.settle_number(at)?;
        return Ok(());
    }
    let format = if serial_is_text(serial) {
        RangeFormat::Text
    } else {
        RangeFormat::Raw
    };
    if start < from {
        let bytes = &buf.row[start as usize..from as usize];
        let chunk = if matches!(format, RangeFormat::Text) {
            until_nul(bytes)
        } else {
            bytes
        };
        put_bytes(out, chunk)?;
        if chunk.len() < bytes.len() {
            overflow_reader_validate_to(reader, p, end)?;
            return Ok(());
        }
    }
    if from < end {
        reader.for_each_range(p, from, end, format, |chunk| put_bytes(out, chunk))?;
    };
    Ok(())
}

/// Only a bare physical column can spill directly to the output. All other
/// expressions have had their inputs requested by the binder.
pub fn push_proj(
    p: &mut Pager,
    q: &Query,
    row: &RowView<'_>,
    e: ExprId,
    tail: RowTail,
    reader: &mut OverflowReader,
    num: &mut Bytes,
    tmp: &mut Bytes,
    out: &mut Output,
) -> Result<(), Error> {
    if tail.over
        && let ExprKind::Col(ci) = q.exprs[e.raw as usize].kind
        && !is_rowid_col(row.table, ci)
    {
        let col = &row.table.cols[ci as usize];
        if col.slot >= 0 {
            let slot = col.slot as u64;
            if slot < row.types.len() as u64 {
                let start = row.offsets[slot as usize];
                let width: u64 = serial_len(row.types[slot as usize])?;
                if start + width > tail.avail && !slot_loaded(q, slot, row.types[slot as usize]) {
                    push_span(
                        p,
                        row.buf(q, tmp),
                        tail,
                        reader,
                        num,
                        row.types[slot as usize],
                        start,
                        width,
                        col.affinity,
                        out,
                    )?;
                    return Ok(());
                }
            }
        }
    }
    let v = eval_expr(q, row, e, tmp)?;
    let buf = row.buf(q, tmp);
    if is_text(v) {
        put_bytes(out, until_nul(val_bytes(v, buf)))?;
    } else if class_rank(v) == 3 {
        put_bytes(out, val_bytes(v, buf))?;
    } else if !matches!(v, Val::Null) {
        let at = out.buf.len() as u64;
        push_val(v, buf, &mut out.buf);
        out.settle_number(at)?;
    };
    Ok(())
}

/// The view of one row's payload: the whole cell on its page, or the prefix in `rowbuf`.
pub fn row_payload<'a>(
    page: &'a [u8],
    cell: TableCell,
    tail: RowTail,
    rowbuf: &'a Bytes,
) -> &'a [u8] {
    if tail.over {
        rowbuf
    } else {
        &page[cell.payload_off as usize..(cell.payload_off + cell.total) as usize]
    }
}

/// For overflowing rows retain the header and local prefix, then pack only
/// demanded fields. Undemanded slots keep logical offsets for direct rendering.
pub fn load_row(
    p: &mut Pager,
    page: &[u8],
    cell: TableCell,
    q: &Query,
    rec: &mut Rec,
    rowbuf: &mut Bytes,
) -> Result<RowTail, Error> {
    let head = &page[cell.payload_off as usize..(cell.payload_off + cell.local) as usize];
    if cell.local == cell.total {
        if q.need > 0 {
            rec_fill(head, q.need, rec)?;
        }
        return Ok(RowTail {
            over: false,
            first: 0,
            local: cell.total,
            total: cell.total,
            avail: cell.total,
        });
    }
    if cell.total > reachable_pages(p) * usable(p) {
        return Err(Error::Corrupt);
    }
    let mut tail = RowTail {
        over: true,
        first: be32(page, cell.payload_off + cell.local)?,
        local: cell.local,
        total: cell.total,
        avail: cell.local,
    };
    rowbuf.clear();
    if q.need == 0 {
        return Ok(tail);
    }
    let hdr: u64 = record_header_len(head)?;
    if hdr > cell.total || hdr > 98_307 {
        return Err(Error::Corrupt);
    }
    rowbuf.push_bytes(head);
    let mut reader = overflow_reader_start(tail);
    if hdr > cell.local {
        overflow_reader_range(&mut reader, p, cell.local, hdr, RangeFormat::Raw, rowbuf)?;
        tail.avail = hdr;
    }
    rec.body = record_prefix(rowbuf, cell.total, q.need, &mut rec.types, &mut rec.offs)?;
    for slot in 0..rec.types.len() as u64 {
        if slot >= q.need_cmp {
            break;
        }
        if !slot_loaded(q, slot, rec.types[slot as usize]) {
            continue;
        }
        let start = rec.offs[slot as usize];
        let width: u64 = serial_len(rec.types[slot as usize])?;
        let end: u64 = start + width;
        if end <= tail.avail {
            continue;
        }
        let at: u64 = if start < tail.avail {
            tail.avail
        } else {
            start
        };
        if rowbuf.len() as u64 + end - at > MAX_BUFFERED_RECORD {
            return Err(Error::ResourceLimit);
        }
        if start >= tail.avail {
            rec.offs[slot as usize] = rowbuf.len() as u64;
        }
        overflow_reader_range(&mut reader, p, at, end, RangeFormat::Raw, rowbuf)?;
    }
    Ok(tail)
}

pub fn no_tail() -> RowTail {
    RowTail {
        over: false,
        first: 0,
        local: 0,
        total: 0,
        avail: 0,
    }
}

/// One row, a table cursor and a join all enter the same pipeline here.
pub fn emit(
    p: &mut Pager,
    q: &Query,
    row: &RowView<'_>,
    tail: RowTail,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    acc.tmp.clear();
    if let Some(fe) = q.filter {
        let matched = matches!(predicate(q, row, fe, &mut acc.tmp)?, Tri::True);
        acc.tmp.clear();
        if !matched {
            return Ok(());
        }
    }
    acc.seen += 1;
    if q.has_agg {
        emit_group(q, row, &mut acc.tmp, &mut acc.buckets)?;
        return Ok(());
    }
    if has_win(q) {
        {
            let row_buf = row.buf(q, &acc.tmp);
            let ordinal = acc.seen;
            win_push_row(row, row_buf, ordinal, &mut acc.results.win)
        }?;
        return Ok(());
    }
    if !q.stream {
        if q.order.is_empty() && !q.distinct && acc.seen <= q.skip_proj {
            acc.results.skipped += 1;
        } else {
            {
                let ordinal = acc.seen;
                project(q, row, ordinal, &mut acc.tmp, &mut acc.results)
            }?;
        }
        if q.order.is_empty()
            && let Some(n) = q.limit
        {
            let cap: u64 = if n > u64::MAX - q.offset {
                u64::MAX
            } else {
                q.offset + n
            };
            if acc.results.rows.len() as u64 + acc.results.skipped >= cap {
                acc.stopped = true;
            }
        }
        return Ok(());
    }
    if acc.seen <= q.offset {
        return Ok(());
    }
    if acc.visible == 0 && acc.header {
        put_header(q, out)?;
    }
    if tail.over {
        acc.overflow.restart(tail);
        if q.cols.len() > 1 {
            acc.overflow.head = tail.first;
        }
    }
    for k in 0..q.cols.len() as u64 {
        if k > 0 {
            put_byte(out, b'\t')?;
        }
        push_proj(
            p,
            q,
            row,
            q.cols[k as usize].expr,
            tail,
            &mut acc.overflow,
            &mut acc.num,
            &mut acc.tmp,
            out,
        )?;
    }
    put_byte(out, b'\n')?;
    acc.visible += 1;
    if let Some(limit) = q.limit
        && acc.visible == limit
    {
        acc.stopped = true;
    };
    Ok(())
}

#[derive(Debug)]
pub struct ScanBuffers {
    pub page: Bytes,
    pub bytes: Bytes,
    pub rec: Rec,
}

impl ScanBuffers {
    pub fn empty() -> ScanBuffers {
        ScanBuffers {
            page: Bytes::new(),
            bytes: Bytes::new(),
            rec: Rec {
                types: Vec::new(),
                offs: Vec::new(),
                body: 0,
            },
        }
    }
}

pub fn scan_buffers(p: &Pager) -> ScanBuffers {
    let mut b = ScanBuffers::empty();
    b.page.make_room(page_size(p));
    b
}

pub fn emit_record(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    page: &[u8],
    cell: TableCell,
    rec: &mut Rec,
    bytes: &mut Bytes,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    let tail = load_row(p, page, cell, q, rec, bytes)?;
    let row = RowView {
        table: t,
        payload: row_payload(page, cell, tail, bytes),
        rowid: cell.rowid,
        types: &rec.types,
        offsets: &rec.offs,
        aggs: &[],
        values: &[],
        sql: live_sql(p),
        wins: None,
        missing: false,
    };
    emit(p, q, &row, tail, acc, out)
}

/// Recognize one unfiltered integer SUM input, optionally alongside
/// count(*). The first row and every change of storage shape still take
/// the ordinary pipeline, which owns group setup, coercion and overflow.
#[derive(Clone, Copy, Debug)]
pub struct SumInput {
    pub slot: u64,
    pub agg: u64,
    pub count: Option<u64>,
}

pub fn sum_input(q: &Query, t: TableRef<'_>) -> Option<SumInput> {
    if !q.has_agg
        || q.needs_sample
        || !q.group_by.is_empty()
        || q.filter.is_some()
        || q.agg_args.len() > 2
    {
        return None;
    }
    let mut sum: Option<u64> = None;
    let mut count: Option<u64> = None;
    for i in 0..q.agg_args.len() as u64 {
        let a = q.agg_args[i as usize];
        if a.distinct || a.filter.is_some() || a.separator.is_some() {
            return None;
        }
        if matches!(a.func, Aggregate::Count) && a.arg.is_none() {
            count = Some(i);
        } else if matches!(a.func, Aggregate::Sum) && sum.is_none() {
            sum = Some(i);
        } else {
            return None;
        }
    }
    let Some(agg) = sum else {
        return None;
    };
    let Some(e) = q.agg_args[agg as usize].arg else {
        return None;
    };
    let ExprKind::Col(ci) = q.exprs[e.raw as usize].kind else {
        return None;
    };
    if ci as u64 >= t.cols.len() as u64 || is_rowid_col(t, ci) {
        return None;
    }
    let col = &t.cols[ci as usize];
    if col.slot < 0 || matches!(col.affinity, Affinity::Real) {
        return None;
    }
    Some(SumInput {
        slot: col.slot as u64,
        agg,
        count,
    })
}

#[inline]
pub fn sum_integer(input: SumInput, rec: &Rec, page: &[u8], base: u64, acc: &mut Acc) -> bool {
    if input.slot >= rec.types.len() as u64 {
        return false;
    }
    let ty = rec.types[input.slot as usize];
    if !serial_is_int(ty) || acc.buckets.groups[0].aggs[input.agg as usize].real {
        return false;
    }
    let v = page_int(page, base + rec.offs[input.slot as usize], ty as u8);
    let Some(next) = add_i(acc.buckets.groups[0].aggs[input.agg as usize].isum, v) else {
        return false;
    };
    acc.buckets.groups[0].aggs[input.agg as usize].isum = next;
    acc.buckets.groups[0].aggs[input.agg as usize].count += 1;
    if let Some(i) = input.count {
        acc.buckets.groups[0].aggs[i as usize].count += 1;
    }
    acc.seen += 1;
    true
}

/// Accumulate the rest of a packed integer run in registers. Stop before
/// overflow or a format change so emit_record still owns SQL coercion.
pub fn sum_packed(
    input: SumInput,
    rec: &Rec,
    page: &[u8],
    h: PageLayout,
    start: u64,
    cell: TableCell,
    shape: u64,
    c: &mut TableCursor,
    acc: &mut Acc,
) -> Result<u64, Error> {
    let end = h.cell(page, start)?;
    let Some(s) = packed_shape(page, end, cell.payload_off, cell.total, shape) else {
        return Ok(0);
    };
    let n = (h.count - start - 1).min((end - h.content) / s.stride);
    let ptr = h.first + 2 * (start + 1);
    let ty = rec.types[input.slot as usize] as u8;
    let at = s.prefix + rec.offs[input.slot as usize];
    let mut total = acc.buckets.groups[0].aggs[input.agg as usize].isum;
    let mut last = cell.rowid;
    let mut i = 0u64;
    while i < n {
        let off = end - (i + 1) * s.stride;
        let Some(id) = packed_key(s, page, ptr + 2 * i, off, last) else {
            break;
        };
        let Some(next) = add_i(total, page_int(page, off + at, ty)) else {
            break;
        };
        total = next;
        last = id;
        i += 1;
    }
    c.last = Some(last);
    acc.buckets.groups[0].aggs[input.agg as usize].isum = total;
    acc.buckets.groups[0].aggs[input.agg as usize].count += i;
    if let Some(k) = input.count {
        acc.buckets.groups[0].aggs[k as usize].count += i;
    }
    acc.seen += i;
    Ok(i)
}

pub fn scan_table(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    range: RowRange,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    let reverse = q.row_order.unwrap_or(false);
    let mut c = TableCursor::open(p, t.root, reverse);
    c.range = range;
    let mut b = scan_buffers(p);
    let input = if p.fast_paths { sum_input(q, t) } else { None };
    let mut shape = 0u64;
    let u = usable(p);
    while !acc.stopped {
        let Some(h) = c.next(p, &mut b.page)? else {
            break;
        };
        let mut i: u64 = 0;
        while i < h.count && !acc.stopped {
            let n: u64 = if reverse { h.count - i - 1 } else { i };
            let page = &b.page[..u as usize];
            let cell = c.cell(page, h, n)?;
            if cell.rowid >= range.lo && cell.rowid <= range.hi {
                let key = if input.is_some() && cell.local == cell.total {
                    short_shape(page, cell.payload_off, cell.total)
                } else {
                    0
                };
                if key != 0
                    && key == shape
                    && let Some(plan) = input
                    && sum_integer(plan, &b.rec, page, cell.payload_off, acc)
                {
                    if !reverse && range.hi == i64::MAX {
                        i += sum_packed(plan, &b.rec, page, h, i, cell, key, &mut c, acc)?;
                    }
                    i += 1;
                    continue;
                }
                emit_record(p, q, t, page, cell, &mut b.rec, &mut b.bytes, acc, out)?;
                shape = key;
            }
            i += 1;
        }
    }
    Ok(())
}

/// Appends one owned value, handing it to the writer whole: a materialized row can hold
/// a large text/blob, and copying it into a growing buffer would cost a second copy.
pub fn push_owned(v: &OwnedVal, out: &mut Output) -> Result<(), Error> {
    match v {
        OwnedVal::Null => Ok(()),
        OwnedVal::Int(i) => {
            let at = out.buf.len() as u64;
            push_i64_text(&mut out.buf, *i);
            out.settle_number(at)
        }
        OwnedVal::Real(f) => {
            let at = out.buf.len() as u64;
            fmt_real(*f, &mut out.buf);
            out.settle_number(at)
        }
        OwnedVal::Text(s) => put_bytes(out, until_nul(s)),
        OwnedVal::Blob(b) => put_bytes(out, b),
    }
}

pub fn render_vals(vals: &[OwnedVal], out: &mut Output) -> Result<(), Error> {
    for k in 0..vals.len() as u64 {
        if k > 0 {
            put_byte(out, b'\t')?;
        }
        push_owned(&vals[k as usize], out)?;
    }
    put_byte(out, b'\n')
}

pub fn render_row_vals(row: &OutRow, out: &mut Output) -> Result<(), Error> {
    render_vals(&row.vals, out)
}

pub fn restrict_rows(r: &mut RowRange, op: u8, n: i64) {
    if op == CMP_EQ {
        if n > r.lo {
            r.lo = n;
        }
        if n < r.hi {
            r.hi = n;
        }
    } else if op == CMP_LE && n < r.hi {
        r.hi = n;
    } else if op == CMP_GE && n > r.lo {
        r.lo = n;
    } else if op == CMP_GT && n >= r.lo {
        if n == i64::MAX {
            r.lo = 1;
            r.hi = 0;
        } else {
            r.lo = n + 1;
        }
    } else if op == CMP_LT && n <= r.hi {
        if n == i64::MIN {
            r.lo = 1;
            r.hi = 0;
        } else {
            r.hi = n - 1;
        }
    }
}

/// How an operand compares with every integer rowid under INTEGER affinity,
/// exactly as `compare` decides: a number, NULL (never true), or a TEXT or
/// BLOB that sorts above every integer.
#[derive(Clone, Copy, Debug)]
pub enum RowidBound {
    Int(i64),
    Real(f64),
    Null,
    Above,
}

/// TEXT converts only when the whole value is numeric (up to a NUL).
pub fn text_bound(b: &[u8]) -> RowidBound {
    match parse_numeric(b, true) {
        Some(Val::Int(n)) => RowidBound::Int(n),
        Some(Val::Real(f)) => RowidBound::Real(f),
        _ => RowidBound::Above,
    }
}

pub fn owned_bound(v: &OwnedVal) -> RowidBound {
    match v {
        OwnedVal::Int(n) => RowidBound::Int(*n),
        OwnedVal::Real(f) => RowidBound::Real(*f),
        OwnedVal::Null => RowidBound::Null,
        OwnedVal::Blob(_) => RowidBound::Above,
        OwnedVal::Text(b) => text_bound(b),
    }
}

/// A literal operand, or `.None` when its bytes lie outside the pool.
pub fn lit_bound(v: Val, lits: &[u8]) -> Option<RowidBound> {
    match v {
        Val::Int(n) => Some(RowidBound::Int(n)),
        Val::Real(f) => Some(RowidBound::Real(f)),
        Val::Null => Some(RowidBound::Null),
        Val::LitBlob { .. } => Some(RowidBound::Above),
        Val::LitText { off, len } => {
            let end = off as u64 + len as u64;
            if end > lits.len() as u64 {
                None
            } else {
                Some(text_bound(&lits[off as u64 as usize..end as usize]))
            }
        }
        _ => None,
    }
}

pub fn empty_rows(r: &mut RowRange) {
    r.lo = 1;
    r.hi = 0;
}

/// `=`, `<`, `<=`, `>` and `>=`: the comparisons a rowid interval expresses.
pub fn rowid_op(op: u8) -> bool {
    op >= CMP_EQ && op <= CMP_GE && op != CMP_NE
}

/// Narrow `r` to the rowids for which `rowid op b` holds, for a `rowid_op`.
pub fn restrict_rowid(r: &mut RowRange, op: u8, b: RowidBound) {
    match b {
        RowidBound::Int(n) => restrict_rows(r, op, n),
        RowidBound::Null => empty_rows(r),
        RowidBound::Above => {
            if op == CMP_EQ || op == CMP_GT || op == CMP_GE {
                empty_rows(r);
            }
        }
        RowidBound::Real(f) => restrict_real(r, op, f),
    }
}

/// Mirror `cmp_int_real`: NaN matches nothing, a REAL beyond the i64 range
/// lies above or below every rowid, and a fractional one moves the edge to its
/// integer neighbour.
pub fn restrict_real(r: &mut RowRange, op: u8, f: f64) {
    if f.is_nan() {
        empty_rows(r);
        return;
    }
    if f >= 9223372036854775808.0 {
        restrict_rowid(r, op, RowidBound::Above);
        return;
    }
    if f < -9223372036854775808.0 {
        if op == CMP_EQ || op == CMP_LT || op == CMP_LE {
            empty_rows(r);
        }
        return;
    }
    let y = f as i64;
    let fy = y as f64;
    if fy == f {
        restrict_rows(r, op, y);
        return;
    }
    if op == CMP_EQ {
        empty_rows(r);
        return;
    }
    // `y` truncates toward zero, so `f` lies strictly between `y` and its neighbour.
    let less = op == CMP_LT || op == CMP_LE;
    if fy < f {
        restrict_rows(r, if less { CMP_LE } else { CMP_GT }, y);
    } else {
        restrict_rows(r, if less { CMP_LT } else { CMP_GE }, y);
    }
}

/// The one integer equal to `b`, or `.None` when no integer is.
pub fn bound_seek(b: RowidBound) -> Option<i64> {
    let mut r = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    restrict_rowid(&mut r, CMP_EQ, b);
    if r.lo == r.hi { Some(r.lo) } else { None }
}

/// The one rowid `rowid = v` can select, or `.None` when no row can match.
pub fn rowid_seek(v: &OwnedVal) -> Option<i64> {
    bound_seek(owned_bound(v))
}

/// The rowid or its alias, compared under INTEGER affinity.
pub fn is_rowid_expr(q: &Query, t: TableRef<'_>, e: ExprId) -> bool {
    if t.without_rowid || !matches!(q.facts[e.raw as usize].aff, Affinity::Integer) {
        return false;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Rowid => true,
        ExprKind::Col(ci) => is_rowid_col(t, ci),
        _ => false,
    }
}

/// The bound operand at `site`, once this execution's values exist.
pub fn site_bound(q: &Query, site: u32, values: &[OwnedVal]) -> Option<RowidBound> {
    if site as u64 >= q.operands.len() as u64 {
        return None;
    }
    let slot = q.operands[site as usize].slot.raw as u64;
    if slot < values.len() as u64 {
        Some(owned_bound(&values[slot as usize]))
    } else {
        None
    }
}

/// An uncoerced `BETWEEN` edge: a bound operand or a literal.
pub fn edge_bound(q: &Query, e: ExprId, values: &[OwnedVal]) -> Option<RowidBound> {
    if !matches!(q.facts[e.raw as usize].aff, Affinity::None) {
        return None;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Extension(site) => site_bound(q, site, values),
        ExprKind::Lit(v) => lit_bound(v, &q.lits),
        _ => None,
    }
}

/// Whether `edge_bound` resolves this edge on every execution.
pub fn exact_edge(q: &Query, e: ExprId) -> bool {
    if !matches!(q.facts[e.raw as usize].aff, Affinity::None) {
        return false;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::Extension(site) => (site as u64) < q.operands.len() as u64,
        ExprKind::Lit(v) => lit_bound(v, &q.lits).is_some(),
        _ => false,
    }
}

/// A conjunct `narrow_bound` folds into the rowid range exactly, so the range
/// alone enforces it and the filter may drop it.
pub fn exact_rowid_bound(q: &Query, t: TableRef<'_>, e: ExprId) -> bool {
    if t.without_rowid {
        return false;
    }
    if rowid_cmp_operand(q, t, e).is_some() {
        return true;
    }
    match q.exprs[e.raw as usize].kind {
        ExprKind::CmpCol(x) => {
            is_rowid_col(t, x.col)
                && matches!(x.aff, Affinity::Integer)
                && rowid_op(x.op)
                && lit_bound(x.lit, &q.lits).is_some()
        }
        ExprKind::Between(b) => {
            !b.negated
                && is_rowid_expr(q, t, b.operand)
                && exact_edge(q, b.lo)
                && exact_edge(q, b.hi)
        }
        _ => false,
    }
}

/// Derive a necessary range only from conjuncts. The original predicate is
/// always evaluated, even at a point seek. Disjunction stays residual.
pub fn narrow_rows(q: &Query, t: TableRef<'_>, e: ExprId, range: &mut RowRange) {
    narrow_bound(q, t, e, &[], range);
}

/// A prepared plan drops each `exact_rowid_bound` conjunct from its residual
/// filter, so every such bound must narrow here exactly as `compare` decides.
pub fn narrow_bound(
    q: &Query,
    t: TableRef<'_>,
    e: ExprId,
    values: &[OwnedVal],
    range: &mut RowRange,
) {
    let kind = q.exprs[e.raw as usize].kind;
    if let ExprKind::And(a, b) = kind {
        narrow_bound(q, t, a, values, range);
        narrow_bound(q, t, b, values, range);
    } else if let Some((op, site)) = rowid_cmp_operand(q, t, e) {
        if let Some(bound) = site_bound(q, site, values) {
            restrict_rowid(range, op, bound);
        }
    } else if let ExprKind::CmpCol(x) = kind
        && is_rowid_col(t, x.col)
    {
        if matches!(x.aff, Affinity::Integer)
            && rowid_op(x.op)
            && let Some(bound) = lit_bound(x.lit, &q.lits)
        {
            restrict_rowid(range, x.op, bound);
        } else if let Val::Int(n) = x.lit {
            restrict_rows(range, x.op, n);
        }
    } else if let ExprKind::Between(b) = kind
        && !b.negated
        && is_rowid_expr(q, t, b.operand)
    {
        if let Some(lo) = edge_bound(q, b.lo, values) {
            restrict_rowid(range, CMP_GE, lo);
        }
        if let Some(hi) = edge_bound(q, b.hi, values) {
            restrict_rowid(range, CMP_LE, hi);
        }
    }
}

/// The affinity a column applies to a compared constant.
pub fn column_affinity(t: TableRef<'_>, ci: u32) -> Affinity {
    if is_rowid_col(t, ci) {
        return Affinity::Integer;
    }
    let idx = ci as u64;
    if idx < t.cols.len() as u64 {
        return t.cols[idx as usize].affinity;
    }
    Affinity::Blob
}

/// Mirrors a comparison when its operands swap sides.
pub fn flip_cmp(op: u8) -> u8 {
    if op == CMP_LT {
        return CMP_GT;
    }
    if op == CMP_LE {
        return CMP_GE;
    }
    if op == CMP_GT {
        return CMP_LT;
    }
    if op == CMP_GE {
        return CMP_LE;
    }
    op
}

pub fn is_rowid_col(t: TableRef<'_>, ci: u32) -> bool {
    if ci == ROWID_COL {
        return true;
    }
    match t.rowid_alias {
        Some(a) => a == ci,
        None => false,
    }
}

/// The access path an execution chose.
#[derive(Clone, Copy, Debug)]
pub enum Plan {
    NoTable,
    Join,
    HashJoin,
    Derived,
    Compound,
    CountStar,
    RowidSeek(i64),
    RowidRange(RowRange),
    IndexEq,
    IndexRange,
    IndexScan,
    PrimaryIndex,
    TableScan,
    LimitZero,
}

/// The rows produced and the path that produced them.
#[derive(Clone, Copy, Debug)]
pub struct Outcome {
    pub rows: u64,
    pub plan: Plan,
    /// Peak admitted output rows plus retained groups in this SELECT.
    /// Excludes hash keys, join inputs and child statements.
    pub peak_rows: u64,
    pub changes: i64,
    pub total_changes: i64,
    pub last_insert_rowid: i64,
    pub used_outer: bool,
    pub used_non_trig_outer: bool,
    /// Whether a script call executed at least one statement (false for empty,
    /// whitespace-, comment-, or `;`-only scripts).
    pub ran: bool,
}

/// A one-line description of an access path, for `--plan`.
pub fn plan_text(p: Plan) -> Str {
    match p {
        Plan::HashJoin => Str::lit("hash join"),
        Plan::Join => Str::lit("nested-loop join"),
        Plan::Derived => Str::lit("derived table scan"),
        Plan::Compound => Str::lit("compound select"),
        Plan::NoTable => Str::lit("constant row (no FROM)"),
        Plan::CountStar => Str::lit("count(*) by counting b-tree cells"),
        Plan::RowidRange(_) => Str::lit("rowid range in the table b-tree"),
        Plan::RowidSeek(_) => Str::lit("rowid seek in the table b-tree"),
        Plan::IndexEq => Str::lit("secondary index equality probe"),
        Plan::IndexRange => Str::lit("secondary index range"),
        Plan::IndexScan => Str::lit("full secondary index scan"),
        Plan::PrimaryIndex => Str::lit("primary index scan (WITHOUT ROWID)"),
        Plan::TableScan => Str::lit("full table scan"),
        Plan::LimitZero => Str::lit("no rows (LIMIT 0)"),
    }
}

/// Branch pages stay in the shared pool; only the landing leaf is copied.
pub fn scan_rowids(
    p: &mut Pager,
    rowids: &[i64],
    q: &Query,
    t: TableRef<'_>,
    index: bool,
    b: &mut ScanBuffers,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<(), Error> {
    let u = usable(p);
    for &target in rowids.iter() {
        if acc.stopped {
            break;
        }
        if let Some(hit) = seek_cell(p, t.root, target, &mut b.page)? {
            emit_record(
                p,
                q,
                t,
                &b.page[..u as usize],
                hit.cell,
                &mut b.rec,
                &mut b.bytes,
                acc,
                out,
            )?;
        } else if index {
            return Err(Error::Corrupt);
        }
    }
    Ok(())
}

pub fn scan_point(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    target: i64,
    b: &mut ScanBuffers,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<Plan, Error> {
    let ids: [i64; 1] = [target];
    scan_rowids(p, &ids, q, t, false, b, acc, out)?;
    Ok(Plan::RowidSeek(target))
}

/// Spend about one probe per covered page of the table beyond the
/// standard floor, at most 131,072 automatic hits (1 MiB of rowids,
/// one-eighth of `MAX_INDEX_IDS`), before abandoning a range for a
/// table scan. Forced indexes keep their explicit limit.
pub fn probe_budget(p: &Pager) -> u64 {
    INDEX_PROBE_CAP.max(page_count(p).min(131_072))
}

pub fn plan_index_keys<'a>(s: &'a Schema, q: &Query, ix: &IndexPlan) -> Option<&'a [IndexKey]> {
    match ix.tail {
        IndexTail::Clustered(ti) => {
            if ti < s.tables.len() as u64
                && let Some(cluster) = &s.tables[ti as usize].cluster
                && cluster.ordered
            {
                return Some(&cluster.terms);
            }
            None
        }
        IndexTail::Primary(i) => {
            if i < s.indexes.len() as u64 && s.indexes[i as usize].predicate.is_empty() {
                return Some(&s.indexes[i as usize].layout.keys);
            }
            None
        }
        IndexTail::Rowid => {
            let src = &q.sources[0];
            for db_ix in s.indexes.iter() {
                if db_ix.root != ix.root
                    || !db_ix.predicate.is_empty()
                    || !name_eq(&db_ix.table, &src.name)
                {
                    continue;
                }
                if let IndexHint::Force(hname) = &src.hint
                    && !name_eq(&db_ix.name, hname)
                {
                    continue;
                }
                return Some(&db_ix.layout.keys);
            }
            None
        }
    }
}

/// A single unfiltered MAX can be reduced to one entry in key order.
#[derive(Clone, Copy, Debug)]
pub enum MaxTarget {
    Rowid,
    Col(u32, Collation),
}

pub fn single_max_target(q: &Query, t: TableRef<'_>) -> Option<MaxTarget> {
    // Tied maxima may differ in storage class, so HAVING can change cardinality.
    if !q.has_agg
        || q.agg_args.len() != 1
        || !q.group_by.is_empty()
        || q.filter.is_some()
        || q.having.is_some()
        || q.defer_filter.is_some()
        || q.defer_key_err
        || q.bad_limit.is_some()
        || q.has_per_row_sub
        || has_win_syntax(q)
        || q.has_ordered_agg
        || q.needs_sample
        || q.stream
        || q.row_order.is_some()
        || !q.arms.is_empty()
        || q.sources.len() != 1
        || !q.value_rows.is_empty()
        || t.root == 0
        || (t.without_rowid && t.root < 2)
    {
        return None;
    }
    let spec = &q.agg_args[0];
    if !matches!(spec.func, Aggregate::Max) || spec.filter.is_some() || spec.separator.is_some() {
        return None;
    }
    let arg = spec.arg?;
    let coll = expr_coll(q, arg);
    let node = &q.exprs[gs_target(q, arg).raw as usize];
    if matches!(coll, Collation::Unknown) || q.exprs[arg.raw as usize].from_outer || node.from_outer
    {
        return None;
    }
    // Zero-slot rowid references can escape needs_sample.
    if q.cols
        .iter()
        .any(|c| !expr_only_cols(q, c.expr, [0; 8], 0, 0))
        || q.order
            .iter()
            .any(|o| !expr_only_cols(q, o.expr, [0; 8], 0, 0))
        || has_clock_defaults(q, t)
    {
        return None;
    }
    if !t.without_rowid
        && (matches!(node.kind, ExprKind::Rowid)
            || matches!(node.kind, ExprKind::Col(rc) if is_rowid_col(t, rc)))
    {
        return Some(MaxTarget::Rowid);
    }
    let ExprKind::Col(ci) = node.kind else {
        return None;
    };
    let col = t.cols.get(ci as usize)?;
    if !fast_col_safe(t, ci) || col.slot < 0 || col.generated_virtual {
        return None;
    }
    Some(MaxTarget::Col(ci, coll))
}

/// Returns `(1, !desc)` for an eligible MAX on the leading key, or
/// `(limit_plus_offset, reverse)` when `keys` starting at
/// `plan_ord_start(access)` orders `q`'s `ORDER BY` terms within `base_cap`
/// and every projection is infallible.
pub fn match_keys_order_limit(
    q: &Query,
    t: TableRef<'_>,
    keys: &[IndexKey],
    access: &IndexAccess,
    base_cap: u64,
) -> Option<(u64, bool)> {
    if q.has_agg {
        if !matches!(access, IndexAccess::All) || base_cap == 0 || q.limit == Some(0) {
            return None;
        }
        let k = keys.first()?;
        let MaxTarget::Col(ci, coll) = single_max_target(q, t)? else {
            return None;
        };
        // ASC puts NULL first and the maximum last; DESC reverses both.
        return (k.column == ci && k.coll == coll).then_some((1, !k.desc));
    }
    if q.row_order.is_some() || !q.group_by.is_empty() || q.distinct || has_win(q) || q.stream {
        return None;
    }
    if q.having.is_some() || q.bad_limit.is_some() || q.defer_key_err || q.defer_filter.is_some() {
        return None;
    }
    if !q.arms.is_empty() || q.sources.len() != 1 || !q.value_rows.is_empty() {
        return None;
    }
    if q.order.is_empty() || has_clock_defaults(q, t) {
        return None;
    }
    let Some(lim) = q.limit else {
        return None;
    };
    if lim == 0 || q.offset > base_cap || lim > base_cap - q.offset {
        return None;
    }
    let cap = lim + q.offset;
    let ord_start = plan_ord_start(access);
    if ord_start > keys.len() as u64 || q.order.len() as u64 > keys.len() as u64 - ord_start {
        return None;
    }
    let mut rev = false;
    for i in 0..q.order.len() as u64 {
        let ok_key = keys[(ord_start + i) as usize];
        if matches!(ok_key.coll, Collation::Unknown) {
            return None;
        }
        let ok_ord = q.order[i as usize];
        if ok_ord.is_ord || !matches!(ok_ord.nulls, NullPlacement::Native) {
            return None;
        }
        let ExprKind::Col(oc) = q.exprs[ok_ord.expr.raw as usize].kind else {
            return None;
        };
        if oc != ok_key.column || is_rowid_col(t, oc) || !fast_col_safe(t, oc) {
            return None;
        }
        if expr_coll(q, ok_ord.expr) != ok_key.coll {
            return None;
        }
        let term_rev = ok_ord.desc != ok_key.desc;
        if i == 0 {
            rev = term_rev;
        } else if term_rev != rev {
            return None;
        }
    }
    for col in q.cols.iter() {
        if !fast_proj_safe(q, t, col.expr) {
            return None;
        }
    }
    Some((cap, rev))
}

/// Returns `(limit_plus_offset, reverse)` when `ix` enforces the full `WHERE`
/// predicate and orders matching entries by `q`'s `ORDER BY` terms (matching
/// collation, direction parity, native NULL placement, and stored non-rowid
/// columns) within `base_cap`, with only infallible projections so skipped
/// rows cannot hide evaluation errors.
pub fn trim_index_order(
    s: &Schema,
    q: &Query,
    t: TableRef<'_>,
    ix: &IndexPlan,
    base_cap: u64,
) -> Option<(u64, bool)> {
    if !ix.all_stripped || has_second_phase(ix) {
        return None;
    }
    let Some(keys) = plan_index_keys(s, q, ix) else {
        return None;
    };
    if q.has_agg && keys.len() as u64 != ix.arity {
        return None;
    }
    match_keys_order_limit(q, t, keys, &ix.access, base_cap)
}

#[derive(Clone, Copy, Debug)]
pub enum PhysicalIndex {
    Done(Plan),
    ListDone(Plan),
    Fallback(RowRange),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowidsPresence {
    #[default]
    Required,
    Optional,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeFallback {
    ProbeIndex,
    StreamIndex,
}

fn sort_unique_index_rowids(ids: &mut [i64]) -> Result<(), Error> {
    sort_i64(ids);
    if ids.windows(2).any(|w| w[0] == w[1]) {
        return Err(Error::Corrupt);
    }
    Ok(())
}

/// Charge misses too. Duplicates within a probe indicate corruption; across probes
/// they are normal when distinct literals compare equal under the index affinity.
fn probe_disjunctive_rowids(
    p: &mut Pager,
    d: &DisjunctiveIndex,
    lits: &[u8],
    range: RowRange,
    cap: u64,
) -> Result<Option<(Vec<i64>, Plan)>, Error> {
    let mut all = Vec::new();
    let mut ids = Vec::new();
    let mut remaining = cap;
    let mut reported = Plan::IndexEq;
    for i in 0..d.values.len() {
        if remaining == 0 {
            return Ok(None);
        }
        let plan = disjunctive_subplan(d, i);
        if i == 0 {
            reported = index_plan(&plan)
        }
        ids.clear();
        index_rowids(p, &plan, lits, remaining, &mut ids)?;
        if ids.len() as u64 >= remaining {
            return Ok(None);
        }
        remaining -= (ids.len() as u64).max(1);
        sort_unique_index_rowids(&mut ids)?;
        all.extend(
            ids.iter()
                .copied()
                .filter(|&id| id >= range.lo && id <= range.hi),
        );
    }
    sort_i64(&mut all);
    all.dedup();
    Ok(Some((all, reported)))
}

#[derive(Debug)]
pub enum IndexProbeResult {
    Empty(RowRange),
    Point(i64),
    Rowids {
        ids: Vec<i64>,
        plan: Plan,
        trimmed: bool,
        presence: RowidsPresence,
        cap: u64,
    },
    Fallback(RowRange),
}

/// Probe rowid bounds and any chosen secondary index without fetching table
/// rows. Returns `.Fallback(range)` only when no index applies or an unforced,
/// untrimmed probe reaches `probe_budget`. Every sorted probe rejects duplicate
/// rowids with `Error.Corrupt` so a corrupt index cannot emit a row twice.
pub fn probe_physical_index(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    s: &Schema,
    index: Option<IndexPlan>,
    fallback: ProbeFallback,
) -> Result<IndexProbeResult, Error> {
    let mut range = RowRange {
        lo: i64::MIN,
        hi: i64::MAX,
    };
    if let Some(fe) = q.filter {
        narrow_rows(q, t, fe, &mut range);
    }
    if range.lo > range.hi {
        return Ok(IndexProbeResult::Empty(range));
    }
    let forced = matches!(q.sources[0].hint, IndexHint::Force(_));
    if !forced && range.lo == range.hi {
        return Ok(IndexProbeResult::Point(range.lo));
    }
    let auto_cap = probe_budget(p);
    if let Some(fe) = q.filter {
        let empty = Plan::RowidRange(RowRange { lo: 1, hi: 0 });
        if !forced && let Some(ids) = select_rowid_in_or(q, t, fe, range, auto_cap, index.as_ref())
        {
            let plan = ids.first().copied().map(Plan::RowidSeek).unwrap_or(empty);
            return Ok(IndexProbeResult::Rowids {
                ids,
                plan,
                trimmed: false,
                presence: RowidsPresence::Optional,
                cap: auto_cap,
            });
        }
        let cap = if forced && fallback == ProbeFallback::ProbeIndex {
            MAX_INDEX_IDS
        } else {
            auto_cap
        };
        if let Some(d) = select_secondary_disjunction(s, q, t, index, cap)? {
            if d.values.is_empty() {
                return Ok(IndexProbeResult::Rowids {
                    ids: Vec::new(),
                    plan: empty,
                    trimmed: false,
                    presence: RowidsPresence::Optional,
                    cap,
                });
            }
            if let Some((mut ids, plan)) = probe_disjunctive_rowids(p, &d, &q.lits, range, cap)? {
                if q.row_order.unwrap_or(false) {
                    ids.reverse()
                }
                return Ok(IndexProbeResult::Rowids {
                    ids,
                    plan,
                    trimmed: false,
                    presence: RowidsPresence::Required,
                    cap,
                });
            }
        }
    }
    if fallback == ProbeFallback::ProbeIndex
        && let Some(ix) = index
    {
        let base_cap: u64 = if forced {
            MAX_INDEX_IDS
        } else {
            probe_budget(p)
        };
        let (trimmed, rev_scan, cap) = match trim_index_order(s, q, t, &ix, base_cap) {
            Some(tr) => (true, tr.1, tr.0),
            None => (false, false, base_cap),
        };
        let mut ids: Vec<i64> = Vec::new();
        let probed = if rev_scan {
            index_rowids_rev(p, &ix, &q.lits, cap, &mut ids)
        } else {
            index_rowids(p, &ix, &q.lits, cap, &mut ids)
        };
        // An unsupported index entry is recoverable only before fetching rows.
        if !forced && trimmed && q.has_agg && matches!(probed, Err(Error::Unsupported)) {
            return Ok(IndexProbeResult::Fallback(range));
        }
        probed?;
        if trimmed || (ids.len() as u64) < cap {
            // Preserve the old table walk's order once past the disk budget,
            // and honor `q.row_order` or trimmed scans. Reject duplicate rowids
            // on every sorted probe regardless of length.
            let expanded = !forced && ids.len() as u64 >= INDEX_PROBE_CAP;
            if trimmed || expanded || q.row_order.is_some() {
                let n = ids.len() as u64;
                if n > 1 {
                    sort_unique_index_rowids(&mut ids)?;
                    if !trimmed && q.row_order.unwrap_or(false) {
                        ids.reverse();
                    }
                }
            }
            return Ok(IndexProbeResult::Rowids {
                ids,
                plan: index_plan(&ix),
                presence: RowidsPresence::Required,
                trimmed,
                cap,
            });
        }
        if forced {
            return Err(Error::ResourceLimit);
        }
    }
    Ok(IndexProbeResult::Fallback(range))
}

/// Run the rowid-bound, point-seek, and optional index-probe prefix of
/// `scan_physical`, honoring `INDEXED BY`. Returns `.Fallback(range)` only when
/// no index applies or an unforced, untrimmed probe reaches `probe_budget` with
/// `acc` and `out` untouched.
pub fn scan_physical_probe(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    s: &Schema,
    index: Option<IndexPlan>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<PhysicalIndex, Error> {
    let probed = probe_physical_index(p, q, t, s, index, ProbeFallback::ProbeIndex)?;
    match probed {
        IndexProbeResult::Empty(range) => Ok(PhysicalIndex::Done(Plan::RowidRange(range))),
        IndexProbeResult::Point(key) => {
            let mut b = scan_buffers(p);
            Ok(PhysicalIndex::Done(scan_point(
                p, q, t, key, &mut b, acc, out,
            )?))
        }
        IndexProbeResult::Rowids {
            ids,
            plan,
            trimmed,
            cap,
            presence,
        } => {
            let mut b = scan_buffers(p);
            scan_rowids(
                p,
                &ids,
                q,
                t,
                presence == RowidsPresence::Required,
                &mut b,
                acc,
                out,
            )?;
            if presence == RowidsPresence::Optional {
                return Ok(PhysicalIndex::ListDone(plan));
            }
            if trimmed && ids.len() as u64 == cap && acc.seen < ids.len() as u64 {
                return Err(Error::Corrupt);
            }
            Ok(PhysicalIndex::Done(plan))
        }
        IndexProbeResult::Fallback(range) => Ok(PhysicalIndex::Fallback(range)),
    }
}

pub fn scan_physical_table(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    range: RowRange,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<Plan, Error> {
    scan_table(p, q, t, range, acc, out)?;
    if range.lo != i64::MIN || range.hi != i64::MAX {
        return Ok(Plan::RowidRange(range));
    }
    Ok(Plan::TableScan)
}

pub fn scan_physical(
    p: &mut Pager,
    q: &Query,
    t: TableRef<'_>,
    s: &Schema,
    index: Option<IndexPlan>,
    acc: &mut Acc,
    out: &mut Output,
) -> Result<Plan, Error> {
    match scan_physical_probe(p, q, t, s, index, acc, out)? {
        PhysicalIndex::Done(plan) | PhysicalIndex::ListDone(plan) => Ok(plan),
        PhysicalIndex::Fallback(range) => scan_physical_table(p, q, t, range, acc, out),
    }
}

pub fn is_count_star(q: &Query) -> bool {
    if q.agg_args.len() != 1
        || q.cols.len() != 1
        || !q.group_by.is_empty()
        || !q.order.is_empty()
        || q.distinct
    {
        return false;
    }
    if !matches!(fast_scan_need(q), Some(0)) {
        return false;
    }
    if q.filter.is_some() || q.having.is_some() || q.limit.is_some() || q.offset != 0 {
        return false;
    }
    let spec = q.agg_args[0];
    matches!(spec.func, Aggregate::Count)
        && spec.arg.is_none()
        && spec.filter.is_none()
        && matches!(q.exprs[q.cols[0].expr.raw as usize].kind, ExprKind::Agg(_))
}

#[inline]
pub fn ticket_valid(pool: &BufferPool, t: Ticket) -> bool {
    if t.slot.raw as u64 >= pool.frames.len() as u64 {
        return false;
    }
    let Some(f) = pool.frames[t.slot.raw as usize] else {
        return false;
    };
    f.tag == t.tag && f.incarnation == t.incarnation && f.content == t.content
}

/// Fetches one page into the pool for `count_cells`, using the snapshot-scoped
/// page memo (`gen != 0`) or `limit` before falling through to `fetch_miss`.
/// Returns `(ticket, missed)` where `false` proves no pool slot was evicted.
#[inline]
pub fn count_fetch(
    p: &mut Pager,
    pgno: u32,
    limit: u64,
    gen_: u64,
) -> Result<(Ticket, bool), Error> {
    if let Some(t) = memo_frame(p, pgno, gen_) {
        count_request(p)?;
        touch_frame(&mut p.pool, t.slot, ReadHint::Scan);
        return Ok((t, false));
    }
    if let Some(t) = main_resident(p, pgno, limit) {
        count_request(p)?;
        touch_frame(&mut p.pool, t.slot, ReadHint::Scan);
        if gen_ != 0 {
            memo_note(p, gen_, t);
        }
        return Ok((t, false));
    }
    if pgno == 0 || pgno as u64 > page_count(p) {
        return Err(Error::Truncated);
    }
    Ok((
        fetch_miss(
            p,
            PageId { raw: pgno },
            VisibilityAt::Current,
            ReadHint::Scan,
            gen_,
        )?,
        true,
    ))
}

/// Whether `q` is a bare single-table `SELECT COUNT(*)` whose entire `WHERE`
/// predicate is enforced by a single-phase, non-NULL equality prefix on `plan`.
/// Callers must gate use on trusted secondary-index consistency.
pub fn is_count_star_eq(q: &Query, plan: &IndexPlan) -> bool {
    if !matches!(plan.tail, IndexTail::Rowid) || !plan.all_stripped || has_second_phase(plan) {
        return false;
    }
    if !q.filter.is_some() || q.defer_filter.is_some() || q.defer_key_err || q.bad_limit.is_some() {
        return false;
    }
    if !q.arms.is_empty() || q.sources.len() != 1 || !q.value_rows.is_empty() {
        return false;
    }
    if q.agg_args.len() != 1
        || has_win_syntax(q)
        || q.cols.len() != 1
        || !q.group_by.is_empty()
        || !q.order.is_empty()
        || q.distinct
    {
        return false;
    }
    if q.having.is_some() || q.limit.is_some() || q.offset != 0 {
        return false;
    }
    if matches!(q.sources[0].hint, IndexHint::Table) {
        return false;
    }
    let spec = q.agg_args[0];
    if !matches!(spec.func, Aggregate::Count)
        || !spec.arg.is_none()
        || !spec.filter.is_none()
        || spec.distinct
    {
        return false;
    }
    if !matches!(q.exprs[q.cols[0].expr.raw as usize].kind, ExprKind::Agg(_)) {
        return false;
    }
    match plan.access {
        IndexAccess::Bounded(_, _, b) => {
            b.equal && matches!(b.lo, Some(e) if !matches!(e.value, Val::Null))
        }
        IndexAccess::Composite(cs) => {
            if cs.eq_count == 0 || cs.has_range || cs.like_byte != 0 {
                return false;
            }
            let n = cs.eq_count as u64;
            if n > 4 {
                return false;
            }
            for i in 0..n {
                let BoundVal::Lit(v) = cs.eq_vals[i as usize] else {
                    return false;
                };
                if matches!(v, Val::Null) {
                    return false;
                }
            }
            true
        }
        IndexAccess::All => false,
    }
}

/// Counts index entries matching a single-phase equality prefix without
/// fetching table rows. Rejects two-phase plans with `Error.Unsupported`.
/// Callers must gate use on trusted secondary-index consistency.
pub fn count_index_eq(p: &mut Pager, plan: &IndexPlan, lits: &[u8]) -> Result<u64, Error> {
    if has_second_phase(plan) {
        return Err(Error::Unsupported);
    }
    let eff = plan_for_phase(plan, 0);
    let mut c = IndexCursor::open_borrowed(p, plan.root, Some(eff));
    let slots: Vec<u64> = Vec::new();
    let mut target: Vec<OwnedVal> = Vec::new();
    let mut total: u64 = 0;
    let max_total: u64 = 0x7fff_ffff_ffff_ffff;
    loop {
        let Some(i) = c.next(p, lits)? else {
            break;
        };
        let (ord, rowid) = c.entry(p, i, &eff, lits, &slots, &mut target)?;
        if matches!(ord, Ordering::Greater) {
            break;
        }
        if matches!(ord, Ordering::Less)
            || (matches!(plan.tail, IndexTail::Rowid) && rowid.is_none())
        {
            return Err(Error::Corrupt);
        }
        if total == max_total {
            return Err(Error::IntegerOverflow);
        }
        total += 1;
    }
    Ok(total)
}

/// Counts every entry of a non-partial index b-tree (both interior separators
/// and leaf cells) without decoding payloads. Enforces `pgno >= 2`, page-count
/// bounds, `MAX_BTREE_DEPTH`, `reachable_pages`, self-loop rejection, and
/// signed-count overflow checks. Callers must gate use on trusted consistency.
pub fn count_index_cells(p: &mut Pager, root: u32) -> Result<u64, Error> {
    let total_pages = page_count(p);
    if root < 2 {
        return Err(Error::Corrupt);
    }
    if root as u64 > total_pages {
        return Err(Error::Truncated);
    }
    let mut pending: Vec<PgNode> = vec![PgNode {
        pgno: root,
        depth: 0,
    }];
    let mut remaining = reachable_pages(p);
    let u = usable(p);
    let mut buf = Bytes::with_capacity(page_size(p) as usize);
    let mut total: u64 = 0;
    let max_total: u64 = 0x7fff_ffff_ffff_ffff;
    while let Some(node) = pending.pop().ok_or(NotFound {}).ok() {
        if node.pgno < 2 {
            return Err(Error::Corrupt);
        }
        if node.pgno as u64 > total_pages {
            return Err(Error::Truncated);
        }
        if remaining == 0 || node.depth > MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        remaining -= 1;
        let _ = page_into(p, node.pgno, &mut buf)?;
        let page = &buf[..u as usize];
        let hdr = page_header_off(node.pgno);
        let h = page_layout(page, hdr)?;
        if h.count > max_total - total {
            return Err(Error::IntegerOverflow);
        }
        if h.kind == PAGE_LEAF_INDEX {
            total += h.count;
        } else if h.kind == PAGE_INTERIOR_INDEX {
            let children: u64 = h.count + 1;
            if node.depth >= MAX_BTREE_DEPTH
                || pending.len() as u64 > remaining
                || children > remaining - pending.len() as u64
            {
                return Err(Error::Corrupt);
            }
            total += h.count;
            for i in 0..children {
                let child: u32 = if i == h.count {
                    page_right_child(page, hdr)?
                } else {
                    be32(page, h.cell(page, i)?)?
                };
                if child < 2 || child == node.pgno {
                    return Err(Error::Corrupt);
                }
                if child as u64 > total_pages {
                    return Err(Error::Truncated);
                }
                pending.push(PgNode {
                    pgno: child,
                    depth: node.depth + 1,
                });
            }
        } else {
            return Err(Error::Corrupt);
        }
    }
    Ok(total)
}

#[derive(Clone, Copy, Debug)]
pub enum Stop {
    Done,
    Pending(u32),
    Fail(Error),
}

#[derive(Clone, Copy, Debug)]
pub struct CountDrain {
    pub next: u64,
    pub requests: u64,
    pub added: u64,
    pub stop: Stop,
}

#[derive(Clone, Copy, Debug)]
pub enum LeafCountSlow {
    Leaf(u16),
    Other,
    Corrupt,
}

/// Fallback for a resident child whose usable page prefix missed
/// `page_leaf_count_fast` (non-zero freeblock, non-leaf page, or corrupt header).
#[inline(never)]
pub fn count_leaf_header_slow(page: &[u8]) -> LeafCountSlow {
    match page_layout(page, 0) {
        Ok(lh) => {
            if lh.kind == PAGE_LEAF_TABLE {
                LeafCountSlow::Leaf(lh.count as u16)
            } else {
                LeafCountSlow::Other
            }
        }
        Err(_) => LeafCountSlow::Corrupt,
    }
}

/// Drain consecutive warm, resident table leaf children of one interior page
/// (passed as its usable prefix `page`) without mutating `p`. Freeblock-free
/// leaves resolve inline via `page_leaf_count_fast`; leaves with freeblocks stay
/// inside the loop through `count_leaf_header_slow` so fragmented tables do not
/// bounce to `count_fetch`.
#[inline]
pub fn count_drain_resident_leaves(
    p: &Pager,
    page: &[u8],
    gen_: u64,
    frame: CountFrame,
    remaining: u64,
    max_requests: u64,
) -> CountDrain {
    let usable_len = page.len() as u64;
    let layout = frame.layout;
    // Guard loop-invariant preconditions once on entry: LLVM cannot deduce them
    // from the stored PageLayout across the call boundary, so without this guard
    // it re-checks them and spills their bounds on every child iteration.
    if gen_ == 0
        || p.memo.pages.is_empty()
        || usable_len < 12
        || usable_len > p.pool.geometry.size
        || frame.hdr > usable_len.wrapping_sub(12)
        || layout.first > usable_len
        || layout.count > usable_len.wrapping_sub(layout.first) >> 1
    {
        return CountDrain {
            next: frame.next,
            requests: 0,
            added: 0,
            stop: Stop::Done,
        };
    }
    let budget = remaining.min(max_requests);
    let mut idx = frame.next;
    let mut requests = 0u64;
    let mut added = 0u64;
    let mut stop: Stop = Stop::Done;
    while idx <= layout.count {
        let Some(child) = page_interior_child(layout, page, frame.hdr, idx) else {
            stop = Stop::Fail(Error::Corrupt);
            break;
        };
        if child < 2 || child == frame.pgno {
            stop = Stop::Fail(Error::Corrupt);
            break;
        }
        let Some(ct) = memo_frame(p, child, gen_) else {
            stop = Stop::Pending(child);
            break;
        };
        let Some(cf) = p.pool.frames[ct.slot.raw as usize] else {
            stop = Stop::Pending(child);
            break;
        };
        if !matches!(cf.heat, Heat::Referenced | Heat::Branch) {
            stop = Stop::Pending(child);
            break;
        }
        if requests == budget {
            stop = Stop::Fail(if requests == remaining {
                Error::Corrupt
            } else {
                Error::ResourceLimit
            });
            break;
        }
        let count = if let LayoutProof::Table(epoch, s) = cf.layout
            && epoch == ct.content
        {
            if s.header.kind != PAGE_LEAF_TABLE {
                stop = Stop::Pending(child);
                break;
            }
            s.header.count
        } else {
            let slab = slot_bytes(&p.pool, ct.slot);
            match page_leaf_count_fast(slab, usable_len) {
                Some(c) => c,
                None => match count_leaf_header_slow(&slab[..usable_len as usize]) {
                    LeafCountSlow::Leaf(c) => c as u64,
                    LeafCountSlow::Other => {
                        stop = Stop::Pending(child);
                        break;
                    }
                    LeafCountSlow::Corrupt => {
                        requests = requests.wrapping_add(1);
                        stop = Stop::Fail(Error::Corrupt);
                        break;
                    }
                },
            }
        };
        requests = requests.wrapping_add(1);
        added = added.wrapping_add(count);
        idx = idx.wrapping_add(1);
    }
    CountDrain {
        next: idx,
        requests,
        added,
        stop,
    }
}

/// Counts every row of a table b-tree on pooled pages without decoding a cell.
/// Uses a bounded depth-first stack (at most `MAX_BTREE_DEPTH` frames) reused
/// across calls, preserving page-budget, depth and child-pointer checks.
pub fn count_cells(p: &mut Pager, root: u32) -> Result<u64, Error> {
    let gen_ = memo_gen(p);
    let limit = main_seek_limit(p);
    let u = usable(p);
    let mut remaining = reachable_pages(p);
    let mut queued: u64 = 0;
    let mut fill_seq: u64 = 0;
    let mut frame_seq: u64 = 0;
    let mut stack = std::mem::take(&mut p.io.count_stack);
    stack.clear();
    let mut total: u64 = 0;
    let mut cur = root;
    loop {
        if remaining == 0 || stack.len() as u64 > MAX_BTREE_DEPTH {
            return Err(Error::Corrupt);
        }
        remaining -= 1;
        let (t, missed) = count_fetch(p, cur, limit, gen_)?;
        if missed {
            fill_seq += 1;
        }
        let mut cached = false;
        let h = if let Some(s) = cached_seek_layout(&p.pool, t) {
            cached = true;
            s.header
        } else {
            // Nothing can evict the just-fetched frame before this borrow.
            page_layout(
                &slot_bytes(&p.pool, t.slot)[..u as usize],
                page_header_off(cur),
            )?
        };
        if h.kind == PAGE_LEAF_TABLE {
            total += h.count;
        } else {
            let children = h.count + 1;
            if h.kind != PAGE_INTERIOR_TABLE
                || stack.len() as u64 >= MAX_BTREE_DEPTH
                || children > remaining - queued
            {
                return Err(Error::Corrupt);
            }
            if !cached {
                let _ = cache_seek_layout(&mut p.pool, t).ok();
            }
            queued += children;
            stack.push(CountFrame {
                pgno: cur,
                hdr: page_header_off(cur),
                next: 0,
                ticket: t,
                layout: h,
            });
            frame_seq = fill_seq;
        }
        let mut found = false;
        while !stack.is_empty() {
            let top_idx = stack.len() as u64 - 1;
            let mut frame = stack[top_idx as usize];
            if frame.next > frame.layout.count {
                let _ = stack.pop().ok_or(NotFound {}).ok();
                frame_seq = u64::MAX;
                continue;
            }
            let mut ft = frame.ticket;
            if fill_seq != 0 && frame_seq != fill_seq {
                if !ticket_valid(&p.pool, ft) {
                    let (reloaded, rm) = count_fetch(p, frame.pgno, limit, gen_)?;
                    if rm {
                        fill_seq += 1;
                    }
                    stack[top_idx as usize].ticket = reloaded;
                    ft = reloaded;
                }
                frame_seq = fill_seq;
            }
            let mut stop: Stop = Stop::Done;
            let mut batch_reqs: u64 = 0;
            let max_reqs = u64::MAX - p.requests;
            if gen_ != 0 {
                let page = &slot_bytes(&p.pool, ft.slot)[..u as usize];
                let d = count_drain_resident_leaves(p, page, gen_, frame, remaining, max_reqs);
                remaining -= d.requests;
                queued -= d.requests;
                batch_reqs = d.requests;
                total += d.added;
                frame.next = d.next;
                stop = d.stop;
            }
            if batch_reqs != 0 {
                p.requests += batch_reqs;
            }
            if let Stop::Fail(e) = stop {
                return Err(e);
            }
            let idx = frame.next;
            if idx > frame.layout.count {
                let _ = stack.pop().ok_or(NotFound {}).ok();
                frame_seq = u64::MAX;
                continue;
            }
            let child = if let Stop::Pending(c) = stop {
                c
            } else {
                let page = &slot_bytes(&p.pool, ft.slot)[..u as usize];
                let Some(c) = page_interior_child(frame.layout, page, frame.hdr, idx) else {
                    return Err(Error::Corrupt);
                };
                if c < 2 || c == frame.pgno {
                    return Err(Error::Corrupt);
                }
                c
            };
            stack[top_idx as usize].next = idx + 1;
            queued -= 1;
            cur = child;
            found = true;
            break;
        }
        if !found {
            break;
        }
    }
    stack.clear();
    let _ = std::mem::replace(&mut p.io.count_stack, stack);
    Ok(total)
}
