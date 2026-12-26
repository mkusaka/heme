//! Passes over whole lines without quotes: telling them apart, copying ranges,
//! dropping CRs, and projections.
use crate::fault::Res;
use crate::host::Host;
use crate::out::{CAP, FLUSH, Out, copy_into};
use heme_csv::FieldSpan;
use heme_csv::simd::{U8x64, below};

/// How the lines of a chunk end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lines {
    Lf,
    Crlf,
}

/// Whether an LF follows every CR of a block. `next` is the start of the block
/// after it.
#[inline(always)]
pub fn crlf_only(data: &[u8], next: usize, cr: u64, lf: u64) -> bool {
    cr & (u64::MAX >> 1) & !(lf >> 1) == 0 && (cr >> 63 == 0 || data.get(next) == Some(&b'\n'))
}

/// The line ends and the number of whole lines in `data`. `None` if there are
/// quotes or lone CRs.
pub fn scan_lines(data: &[u8], quote: u8) -> Option<(Lines, usize)> {
    let (mut at, mut rows, mut lines) = (0, 0, Lines::Lf);
    while at + 64 <= data.len() {
        let v = U8x64::load(data, at);
        let (lf, cr) = (v.eq(b'\n'), v.eq(b'\r'));
        if v.eq(quote).any() {
            return None;
        }
        if cr.any() {
            lines = Lines::Crlf;
            if !crlf_only(data, at + 64, cr.bitmask(), lf.bitmask()) {
                return None;
            }
        }
        rows += lf.count();
        at += 64;
    }
    for (i, b) in data.iter().enumerate().skip(at) {
        if *b == quote {
            return None;
        }
        if *b == b'\r' {
            lines = Lines::Crlf;
            if data.get(i + 1) != Some(&b'\n') {
                return None;
            }
        }
        rows += usize::from(*b == b'\n');
    }
    Some((lines, rows))
}

/// The byte range of `take` lines after the first `skip` ones.
pub fn lines_range(data: &[u8], skip: usize, take: Option<usize>) -> (usize, usize) {
    let last = take.map(|n| skip.saturating_add(n));
    if last == Some(skip) {
        return (0, 0);
    }
    let mut from = if skip == 0 { 0 } else { data.len() };
    let mut to = data.len();
    let (mut rows, mut at) = (0, 0);
    // Where the k-th line of a block ends, counted from 1.
    let nth = |mut m: u64, k: usize| {
        for _ in 1..k {
            m &= m - 1;
        }
        m.trailing_zeros() as usize + 1
    };
    while at + 64 <= data.len() {
        let lf = U8x64::load(data, at).eq(b'\n');
        let n = lf.count();
        if skip > rows && skip <= rows + n {
            from = at + nth(lf.bitmask(), skip - rows);
        }
        if let Some(last) = last
            && last > rows
            && last <= rows + n
        {
            to = at + nth(lf.bitmask(), last - rows);
        }
        rows += n;
        at += 64;
    }
    for (i, b) in data.iter().enumerate().skip(at) {
        if *b == b'\n' {
            rows += 1;
            if rows == skip {
                from = i + 1;
            }
            if last == Some(rows) {
                to = i + 1;
            }
        }
    }
    (from, to)
}

/// Copies whole lines, dropping CRs if there are any, and replacing one byte by
/// another.
pub fn append_plain(out: &mut Out, data: &[u8], crlf: bool, map: Option<(u8, u8)>) {
    if !crlf && map.is_none() {
        return out.append(data);
    }
    let (a, b) = map.unwrap_or((0, 0));
    out.ensure(data.len());
    let to = &mut out.buf[out.len..];
    let (mut at, mut n) = (0, 0);
    while at + 64 <= data.len() {
        let v = U8x64::load(data, at);
        let cr = v.eq(b'\r');
        v.eq(a).select(U8x64::splat(b), v).store(to, n);
        if !crlf || !cr.any() {
            n += 64;
        } else {
            let mut left = cr.bitmask();
            let first = left.trailing_zeros() as usize;
            left &= left - 1;
            let after = at + first + 1;
            if left == 0 && after + 64 <= data.len() {
                // Usually a line is longer than a block. What this writes too
                // much is overwritten next.
                let v = U8x64::load(data, after);
                v.eq(a).select(U8x64::splat(b), v).store(to, n + first);
                n += 63;
            } else {
                let mut end = n + first;
                for i in n + first + 1..n + 64 {
                    to[end] = to[i];
                    end += usize::from(to[i] != b'\r');
                }
                n = end;
            }
        }
        at += 64;
    }
    for c in &data[at..] {
        if *c != b'\r' {
            to[n] = if *c == a { b } else { *c };
            n += 1;
        }
    }
    out.len += n;
}

/// `append_plain` for lines that nothing is known about yet: `None`, and no
/// output, if there are quotes, CRs or tabs. Turns `delim` into a tab and
/// returns the number of lines.
pub fn append_as_tsv(out: &mut Out, data: &[u8], delim: u8, quote: u8) -> Option<usize> {
    out.ensure(data.len());
    let to = &mut out.buf[out.len..out.len + data.len()];
    let (mut at, mut rows) = (0, 0);
    while at + 64 <= data.len() {
        let v = U8x64::load(data, at);
        if (v.eq(quote) | v.eq(b'\r') | v.eq(b'\t')).any() {
            return None;
        }
        rows += v.eq(b'\n').count();
        let tabs = U8x64::splat(b'\t');
        v.eq(delim).select(tabs, v).store(to, at);
        at += 64;
    }
    for (b, to) in data.iter().zip(to).skip(at) {
        if *b == quote || *b == b'\r' || *b == b'\t' {
            return None;
        }
        rows += usize::from(*b == b'\n');
        *to = if *b == delim { b'\t' } else { *b };
    }
    out.len += data.len();
    Some(rows)
}

/// Passes the delimiters `d` of a block. Returns the field of column `target`
/// if it ends at one of them.
#[inline(always)]
pub fn target_field(
    base: usize,
    d: u64,
    target: usize,
    col: &mut usize,
    start: &mut usize,
) -> Option<(usize, usize)> {
    if d == 0 {
        return None;
    }
    let first = *col;
    *col += d.count_ones() as usize;
    let mut found = None;
    if target >= first && target < *col {
        let mut left = d;
        let mut from = *start;
        for _ in first..target {
            from = base + left.trailing_zeros() as usize + 1;
            left &= left - 1;
        }
        found = Some((from, base + left.trailing_zeros() as usize));
    }
    *start = base + 64 - d.leading_zeros() as usize;
    found
}

/// How far a pass came before it ran out of room or met a record it cannot
/// write.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Step {
    /// The start of the first record that was not written.
    pub next: usize,
    pub rows: usize,
    /// The end of the output.
    pub len: usize,
    /// It stopped at a record with more fields than the header.
    pub extra: bool,
}

/// Copies 32 bytes, of which the first few matter.
#[inline(always)]
pub fn copy_wild(to: &mut [u8], at: usize, from: &[u8], start: usize) {
    to[at..at + 32].copy_from_slice(&from[start..start + 32]);
}

/// A projection of plain lines.
pub struct Projection<'a> {
    pub data: &'a [u8],
    pub delim: u8,
    pub quote: u8,
    pub crlf: bool,
    /// Distinct input columns in input order.
    pub cols: &'a [usize],
    /// The place of each output column among `cols`; `None` if they are equal.
    pub remap: Option<&'a [usize]>,
}

/// The output of a projection.
struct Fields<'a> {
    data: &'a [u8],
    to: &'a mut [u8],
    len: usize,
}

impl Fields<'_> {
    #[inline(always)]
    fn push(&mut self, b: u8) -> Option<()> {
        *self.to.get_mut(self.len)? = b;
        self.len += 1;
        Some(())
    }

    /// `None` if there is not enough room.
    #[inline(always)]
    fn field(&mut self, start: usize, end: usize) -> Option<()> {
        let n = end - start;
        if n <= 32 && self.len + 32 <= self.to.len() && start + 32 <= self.data.len() {
            copy_wild(self.to, self.len, self.data, start);
            self.len += n;
        } else if n <= self.to.len() - self.len {
            self.len = copy_into(self.to, self.len, &self.data[start..end]);
        } else {
            return None;
        }
        Some(())
    }
}

/// Where a projection is within the current record.
#[derive(Clone, Copy)]
struct Place {
    col: usize,
    start: usize,
    /// How many of the wanted columns were found.
    found: usize,
    want: usize,
    /// The only wanted column was found empty.
    empty: bool,
}

impl Projection<'_> {
    /// Takes the field `start..end` as the next wanted one.
    #[inline(always)]
    fn take<const REMAP: bool>(
        &self,
        at: &mut Place,
        end: usize,
        slots: &mut [FieldSpan],
        out: &mut Fields,
    ) -> Option<()> {
        if REMAP {
            slots[at.found] = FieldSpan::plain(at.start, end);
        } else {
            if at.found > 0 {
                out.push(self.delim)?;
            }
            at.empty = self.cols.len() == 1 && at.start == end;
            out.field(at.start, end)?;
        }
        at.found += 1;
        at.want = self.cols.get(at.found).copied().unwrap_or(usize::MAX);
        Some(())
    }

    #[inline(always)]
    fn delims<const REMAP: bool>(
        &self,
        base: usize,
        mut d: u64,
        at: &mut Place,
        slots: &mut [FieldSpan],
        out: &mut Fields,
    ) -> Option<()> {
        if d == 0 {
            return Some(());
        }
        let end = at.col + d.count_ones() as usize;
        while at.want < end {
            for _ in at.col..at.want {
                at.start = base + d.trailing_zeros() as usize + 1;
                d &= d - 1;
            }
            at.col = at.want + 1;
            let stop = base + d.trailing_zeros() as usize;
            d &= d - 1;
            self.take::<REMAP>(at, stop, slots, out)?;
            at.start = stop + 1;
        }
        if d != 0 {
            at.start = base + 64 - d.leading_zeros() as usize;
        }
        at.col = end;
        Some(())
    }

    /// Ends the record `first..lf`.
    #[inline(always)]
    fn end_row<const REMAP: bool>(
        &self,
        first: usize,
        lf: usize,
        at: &mut Place,
        slots: &mut [FieldSpan],
        out: &mut Fields,
    ) -> Option<()> {
        let stop = lf - usize::from(self.crlf && lf > first && self.data[lf - 1] == b'\r');
        if first < stop && at.col == at.want {
            self.take::<REMAP>(at, stop, slots, out)?;
        }
        let n = self.cols.len();
        if let Some(remap) = self.remap.filter(|_| REMAP) {
            for (i, slot) in remap.iter().enumerate() {
                if i > 0 {
                    out.push(self.delim)?;
                }
                // The columns behind the end of the record are empty.
                if *slot < at.found {
                    out.field(slots[*slot].start, slots[*slot].end)?;
                }
            }
        } else if n == 1 && (at.found == 0 || at.empty) {
            // One empty field needs quotes to differ from a blank line.
            out.push(self.quote)?;
            out.push(self.quote)?;
        } else {
            for _ in at.found.max(1)..n {
                out.push(self.delim)?;
            }
        }
        out.push(b'\n')
    }

    /// Writes records from `from` on until the buffer is full.
    fn run<const REMAP: bool>(&self, from: usize, slots: &mut [FieldSpan], out: &mut Out) -> Step {
        let end = self.data.len();
        let mut step = Step {
            next: from,
            len: out.len,
            ..Step::default()
        };
        let mut fields = Fields {
            data: self.data,
            len: out.len,
            to: &mut out.buf,
        };
        let begin = |start| Place {
            col: 0,
            start,
            found: 0,
            want: self.cols[0],
            empty: false,
        };
        let (mut at, mut base) = (begin(from), from);
        macro_rules! end_row {
            ($lf:expr) => {{
                if self
                    .end_row::<REMAP>(step.next, $lf, &mut at, slots, &mut fields)
                    .is_none()
                {
                    return step;
                }
                step = Step {
                    next: $lf + 1,
                    rows: step.rows + 1,
                    len: fields.len,
                    extra: false,
                };
                at = begin(step.next);
            }};
        }
        while base + 64 <= end {
            let v = U8x64::load(self.data, base);
            let (mut delims, mut ends) = (v.eq(self.delim).bitmask(), v.eq(b'\n').bitmask());
            while ends != 0 {
                let bit = ends.trailing_zeros() as usize;
                ends &= ends - 1;
                let d = delims & below(bit);
                delims &= !below(bit);
                if self
                    .delims::<REMAP>(base, d, &mut at, slots, &mut fields)
                    .is_none()
                {
                    return step;
                }
                end_row!(base + bit);
            }
            if self
                .delims::<REMAP>(base, delims, &mut at, slots, &mut fields)
                .is_none()
            {
                return step;
            }
            base += 64;
        }
        while base < end {
            if self.data[base] == self.delim {
                if self
                    .delims::<REMAP>(base, 1, &mut at, slots, &mut fields)
                    .is_none()
                {
                    return step;
                }
            } else if self.data[base] == b'\n' {
                end_row!(base);
            }
            base += 1;
        }
        step
    }
}

/// Runs `step` over whole lines until all are written, making room or flushing
/// whenever it stops. `room` is what one record of a length may need. Returns
/// how much of `data` was written.
pub fn drive(
    host: &mut dyn Host,
    out: &mut Out,
    data: &[u8],
    wide: bool,
    room: impl Fn(usize) -> usize,
    rows: &mut usize,
    mut step: impl FnMut(usize, &mut Out) -> Step,
) -> Res<usize> {
    let mut at = 0;
    out.ensure(CAP.max(room(0)));
    while at < data.len() {
        if wide && out.len >= FLUSH {
            out.flush(host)?;
        }
        let mut done = step(at, out);
        if done.next == at && !done.extra {
            // Not even one record fits.
            if wide {
                out.flush(host)?;
            }
            let end = memchr::memchr(b'\n', &data[at..]).unwrap_or(data.len() - at);
            let rest = if wide { 0 } else { 2 * (data.len() - at) + CAP };
            out.ensure(room(end).max(rest));
            done = step(at, out);
        }
        out.len = done.len;
        *rows += done.rows;
        if done.extra || done.next == at {
            if wide {
                out.check(host)?;
            }
            return Ok(done.next);
        }
        at = done.next;
        if at < data.len() && !wide {
            out.ensure(3 * (data.len() - at) + 128);
        }
    }
    out.check(host)?;
    Ok(at)
}

impl Projection<'_> {
    /// Writes all records and returns how many there are.
    pub fn write(&self, host: &mut dyn Host, slots: &mut [FieldSpan], out: &mut Out) -> Res<usize> {
        let mut rows = 0;
        let fields = self.remap.map_or(self.cols.len(), <[usize]>::len);
        let copies = if self.remap.is_some() { fields } else { 1 };
        // Repeated columns can make the output much longer than the input.
        let wide = fields > 64;
        let room = |line: usize| line * copies + fields + 64;
        let step = |at: usize, out: &mut Out| {
            if self.remap.is_some() {
                self.run::<true>(at, slots, out)
            } else {
                self.run::<false>(at, slots, out)
            }
        };
        drive(host, out, self.data, wide, room, &mut rows, step)?;
        Ok(rows)
    }
}
