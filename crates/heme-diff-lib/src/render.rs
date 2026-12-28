//! `pkg/diff/render.blood`.
use crate::*;

/// Text decoration is applied as lines are emitted, before their newline.
/// A marker that follows an unterminated line is never part of that line.
#[derive(Clone, Copy, Debug)]
pub struct Presentation {
    pub color: bool,
    pub expand_tabs: bool,
    pub initial_tab: bool,
    pub suppress_blank_empty: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Plain,
    Header,
    Range,
    Removed,
    Added,
}

#[inline]
pub fn start_ink(out: &mut Bytes, ink: Ink) {
    match ink {
        Ink::Plain => {}
        Ink::Header => rt::push_bytes(out, "\x1b[1m".as_bytes()),
        Ink::Range => rt::push_bytes(out, "\x1b[36m".as_bytes()),
        Ink::Removed => rt::push_bytes(out, "\x1b[31m".as_bytes()),
        Ink::Added => rt::push_bytes(out, "\x1b[32m".as_bytes()),
    }
}

#[inline]
pub fn end_ink(out: &mut Bytes, ink: Ink) {
    if ink != Ink::Plain {
        rt::push_bytes(out, "\x1b[0m".as_bytes());
    }
}

/// Append `label` using GNU diffutils C-locale quoting so embedded line breaks stay on one line.
#[cold]
pub(crate) fn push_quoted_label(out: &mut Bytes, label: &[u8]) {
    rt::push_byte(out, b'"');
    for &c in label.iter() {
        match c {
            b'\n' => rt::push_bytes(out, "\\n".as_bytes()),
            b'\r' => rt::push_bytes(out, "\\r".as_bytes()),
            b'\t' => rt::push_bytes(out, "\\t".as_bytes()),
            7 => rt::push_bytes(out, "\\a".as_bytes()),
            8 => rt::push_bytes(out, "\\b".as_bytes()),
            11 => rt::push_bytes(out, "\\v".as_bytes()),
            12 => rt::push_bytes(out, "\\f".as_bytes()),
            b'"' | b'\\' => {
                rt::push_byte(out, b'\\');
                rt::push_byte(out, c);
            }
            _ => {
                if c < b' ' || c >= 127 {
                    rt::push_byte(out, b'\\');
                    rt::push_byte(out, b'0' + (c >> 6));
                    rt::push_byte(out, b'0' + ((c >> 3) & 7));
                    rt::push_byte(out, b'0' + (c & 7));
                } else {
                    rt::push_byte(out, c);
                }
            }
        }
    }
    rt::push_byte(out, b'"');
}

/// Append one patch header line (`prefix`, `label`, and `\n`), C-quoting `label` when it contains
/// `\n` or `\r` so a label cannot inject a second header or hunk line.
pub fn push_title(out: &mut Bytes, prefix: &str, label: &[u8], color: bool) {
    if color {
        start_ink(out, Ink::Header);
    }
    rt::push_bytes(out, prefix.as_bytes());
    if matches!(rt::bytes::find_any2(label, b'\n', b'\r'), None) {
        rt::push_bytes(out, label);
    } else {
        push_quoted_label(out, label);
    }
    if color {
        end_ink(out, Ink::Header);
    }
    rt::push_byte(out, b'\n');
}

/// A resumable run of original lines. `offset` counts input bytes in the
/// current line, so a single enormous line can cross many output buffers
/// without repeating its prefix, color, or end-of-file marker.
#[derive(Clone, Copy, Debug)]
pub struct Rows {
    pub(crate) done: u64,
    pub(crate) offset: u64,
    pub(crate) column: u64,
}

impl Rows {
    /// Returns a fresh `Rows` cursor at the start of a line run.
    pub fn new() -> Rows {
        Rows {
            done: 0,
            offset: 0,
            column: 0,
        }
    }
}

pub(crate) fn lead(out: &mut Bytes, prefix: &str, p: Presentation) {
    if prefix.is_empty() {
        return;
    }
    if p.initial_tab {
        if prefix.len() > 1 || prefix.as_bytes()[0] != b' ' {
            rt::push_byte(out, prefix.as_bytes()[0]);
        }
        rt::push_byte(out, b'\t');
    } else {
        rt::push_bytes(out, prefix.as_bytes());
    }
}

#[cold]
pub(crate) fn expand(
    w: &mut Rows,
    out: &mut Bytes,
    line: &[u8],
    prefix: &str,
    p: Presentation,
    limit: u64,
) {
    let start = w.offset;
    while w.offset < line.len() as u64 && (w.offset == start || (out.len() as u64) < limit) {
        let ch = line[w.offset as usize];
        w.offset += 1;
        match ch {
            b'\t' => {
                let n = 8 - w.column % 8;
                for _ in 0..n {
                    rt::push_byte(out, b' ');
                }
                w.column += n;
            }
            b'\r' => {
                rt::push_byte(out, ch);
                w.column = 0;
                // Normal and context repeat the two-byte leader on overprint.
                if w.offset < line.len() as u64 && prefix.len() > 1 {
                    lead(out, prefix, p);
                }
            }
            8 => {
                if w.column > 0 {
                    rt::push_byte(out, ch);
                    w.column -= 1;
                }
            }
            _ => {
                rt::push_byte(out, ch);
                if ch >= b' ' && ch < 127 {
                    w.column += 1;
                }
            }
        }
    }
}

/// Inline copy into a `SpareWriter` that keeps 1..64-byte lines inline via two `<= 32`-byte
/// `push_bytes` calls instead of hitting `@cold` `spare_push_bytes_slow` for 33..=64-byte lines.
#[inline(always)]
pub(crate) fn spare_push_bytes_fast(sw: &mut SpareWriter, src: &[u8]) {
    let n = src.len() as u64;
    if n <= 32 {
        sw.push_bytes(src);
    } else if n <= 64 {
        sw.push_bytes(&src[..32]);
        sw.push_bytes(&src[32..n as usize]);
    } else {
        sw.push_bytes(src);
    }
}

#[inline(always)]
pub(crate) fn rows_push_spare(
    sw: &mut SpareWriter,
    budget: u64,
    d: &[u8],
    starts: &[u64],
    start_i: u64,
    fast_to: u64,
    base_off: u64,
    p0: u8,
    p1: u8,
    plen: u64,
) -> u64 {
    let mut prev = base_off;
    let mut used: u64 = 0;
    let mut i = start_i;
    while i < fast_to {
        let cur = starts[i.wrapping_add(1) as usize];
        let ln = cur.wrapping_sub(prev);
        if cur <= prev
            || d[cur.wrapping_sub(1) as usize] != b'\n'
            || ln.wrapping_add(plen) > budget.wrapping_sub(used)
        {
            break;
        }
        sw.push(p0);
        if plen == 2 {
            sw.push(p1);
        }
        spare_push_bytes_fast(sw, &d[prev as usize..cur as usize]);
        used = used.wrapping_add(ln.wrapping_add(plen));
        prev = cur;
        i = i.wrapping_add(1);
    }
    i.wrapping_sub(start_i)
}

#[inline(always)]
pub(crate) fn rows_push_fast(
    out: &mut Bytes,
    fast_need: u64,
    d: &[u8],
    starts: &[u64],
    start_i: u64,
    fast_to: u64,
    base_off: u64,
    p0: u8,
    p1: u8,
    plen: u64,
) -> u64 {
    let mut wrote: u64 = 0;
    let _ = write_spare(out, fast_need, |sw: &mut SpareWriter| {
        wrote = rows_push_spare(
            sw, fast_need, d, starts, start_i, fast_to, base_off, p0, p1, plen,
        );
    });
    wrote
}

impl Rows {
    /// Append lines [from, to). Drain `out` and resume on false. `limit` is a
    /// soft byte cap: a prefix, tab stop or EOF marker may cross the boundary.
    /// An empty prefix copies script data, without adding newlines or markers.
    pub fn push(
        &mut self,
        out: &mut Bytes,
        d: &[u8],
        starts: &[u64],
        from: u64,
        to: u64,
        prefix: &str,
        ink: Ink,
        p: Presentation,
        limit: u64,
    ) -> bool {
        let cap = limit.max(1u64);
        let shade = if p.color { ink } else { Ink::Plain };
        let simple = !p.expand_tabs && !p.initial_tab && !p.suppress_blank_empty;
        let plain = simple && shade == Ink::Plain;
        let plen = prefix.len() as u64;
        let one_byte = plen == 1;
        let p0: u8 = if plen >= 1 { prefix.as_bytes()[0] } else { 0 };
        let p1: u8 = if plen == 2 { prefix.as_bytes()[1] } else { 0 };
        if plain
            && (plen == 1 || plen == 2)
            && self.offset == 0
            && from.wrapping_add(self.done).wrapping_add(1) < to
            && (out.len() as u64) < cap
            && to < starts.len() as u64
        {
            let start_i = from.wrapping_add(self.done);
            let base_off = starts[start_i as usize];
            let end_off = starts[to as usize];
            let room = cap.wrapping_sub(out.len() as u64);
            if end_off > base_off && end_off <= d.len() as u64 {
                let fast_to = if d[end_off.wrapping_sub(1) as usize] == b'\n' {
                    to
                } else {
                    to.wrapping_sub(1)
                };
                if fast_to > start_i.wrapping_add(1) {
                    let fast_end = starts[fast_to as usize];
                    let prefix_bytes = fast_to.wrapping_sub(start_i).wrapping_mul(plen);
                    let total_bytes = fast_end.wrapping_sub(base_off);
                    let fast_need =
                        if prefix_bytes <= room && total_bytes <= room.wrapping_sub(prefix_bytes) {
                            prefix_bytes.wrapping_add(total_bytes)
                        } else {
                            room
                        };
                    let wrote = rows_push_fast(
                        out, fast_need, d, starts, start_i, fast_to, base_off, p0, p1, plen,
                    );
                    if wrote > 0 {
                        self.done = self.done.wrapping_add(wrote);
                        if from.wrapping_add(self.done) >= to {
                            return true;
                        }
                        if from.wrapping_add(self.done) < fast_to {
                            return false;
                        }
                    }
                }
            }
        }
        while from.wrapping_add(self.done) < to {
            if out.len() as u64 >= cap {
                return false;
            }
            let i = from.wrapping_add(self.done);
            let lo = starts[i as usize];
            let hi = starts[i.wrapping_add(1) as usize];
            let complete = d[hi.wrapping_sub(1) as usize] == b'\n';
            if plain
                && complete
                && self.offset == 0
                && hi.wrapping_sub(lo) <= cap.wrapping_sub(out.len() as u64)
            {
                if one_byte {
                    rt::push_byte(out, p0);
                } else {
                    rt::push_bytes(out, prefix.as_bytes());
                }
                rt::push_bytes(out, &d[lo as usize..hi as usize]);
                self.done = self.done.wrapping_add(1);
                continue;
            }
            let end = if complete { hi.wrapping_sub(1) } else { hi };
            if self.offset == 0 {
                start_ink(out, shade);
                if p.suppress_blank_empty && end == lo && !prefix.is_empty() {
                    if prefix.as_bytes()[0] != b' ' {
                        rt::push_byte(out, prefix.as_bytes()[0]);
                    }
                } else {
                    lead(out, prefix, p);
                }
            }
            if p.expand_tabs {
                expand(self, out, &d[lo as usize..end as usize], prefix, p, cap);
            } else {
                // Always consume at least one byte after writing a prefix.
                let room = if (out.len() as u64) < cap {
                    cap.wrapping_sub(out.len() as u64)
                } else {
                    1
                };
                let n = end.wrapping_sub(lo).wrapping_sub(self.offset).min(room);
                rt::push_bytes(
                    out,
                    &d[lo.wrapping_add(self.offset) as usize
                        ..lo.wrapping_add(self.offset).wrapping_add(n) as usize],
                );
                self.offset = self.offset.wrapping_add(n);
            }
            if self.offset < end.wrapping_sub(lo) {
                return false;
            }
            end_ink(out, shade);
            if complete {
                rt::push_byte(out, b'\n');
            } else if !prefix.is_empty() {
                rt::push_bytes(out, "\n\\ No newline at end of file\n".as_bytes());
            }
            self.offset = 0;
            self.column = 0;
            self.done = self.done.wrapping_add(1);
        }
        true
    }
}

/// Ranges in the patch are one-based except at a pure insertion/deletion:
/// an empty side names the line immediately *before* the change.
pub(crate) fn push_count(out: &mut Bytes, start: u64, count: u64) {
    rt::bytes::bytes_::push_u64(out, if count == 0 { start } else { start + 1 });
    if count != 1 {
        rt::push_byte(out, b',');
        rt::bytes::bytes_::push_u64(out, count);
    }
}

/// One unified hunk. Step zero emits the header, then each step consumes
/// one edit or its clipped context. No caller has to collect whole hunks.
#[derive(Clone, Copy, Debug)]
pub struct Unified {
    pub(crate) step: u64,
    pub(crate) rows: Rows,
}

impl Unified {
    /// Returns a fresh `Unified` hunk writer starting at the `@@` header.
    pub fn new() -> Unified {
        Unified {
            step: 0,
            rows: Rows::new(),
        }
    }
}

impl Unified {
    pub fn push(
        &mut self,
        out: &mut Bytes,
        a: &[u8],
        b: &[u8],
        c: &Comparison,
        h: Section,
        base: u64,
        p: Presentation,
        limit: u64,
    ) -> bool {
        if self.step == 0 {
            if p.color {
                start_ink(out, Ink::Range);
            }
            rt::push_bytes(out, "@@ -".as_bytes());
            push_count(out, base + h.a0, h.a1 - h.a0);
            rt::push_bytes(out, " +".as_bytes());
            push_count(out, base + h.b0, h.b1 - h.b0);
            rt::push_bytes(out, " @@".as_bytes());
            if p.color {
                end_ink(out, Ink::Range);
            }
            rt::push_byte(out, b'\n');
            self.step = 1;
        }
        while self.step <= h.parts() {
            let e = h.part(&c.edits, self.step - 1);
            let done = if matches!(e.op, EditOp::Insert) {
                self.rows.push(
                    out,
                    b,
                    &c.right,
                    e.b_start,
                    e.b_start + e.b_len,
                    "+",
                    Ink::Added,
                    p,
                    limit,
                )
            } else {
                let prefix: &str = if matches!(e.op, EditOp::Equal) {
                    " "
                } else {
                    "-"
                };
                let ink = if matches!(e.op, EditOp::Equal) {
                    Ink::Plain
                } else {
                    Ink::Removed
                };
                self.rows.push(
                    out,
                    a,
                    &c.left,
                    e.a_start,
                    e.a_start + e.a_len,
                    prefix,
                    ink,
                    p,
                    limit,
                )
            };
            if !done {
                return false;
            }
            self.step += 1;
            self.rows = Rows::new();
        }
        true
    }
}
