//! Runs of input lines with a leader, written in pieces of a bounded size.
use crate::script::Lines;

/// How lines look, apart from the output format.
#[derive(Clone, Copy, Default, Debug)]
pub struct Presentation {
    pub color: bool,
    pub expand_tabs: bool,
    pub initial_tab: bool,
    pub suppress_blank_empty: bool,
}

pub const PLAIN: &str = "";
pub const BOLD: &str = "\x1b[1m";
pub const CYAN: &str = "\x1b[36m";
pub const RED: &str = "\x1b[31m";
pub const GREEN: &str = "\x1b[32m";

fn start_ink(out: &mut Vec<u8>, ink: &str) {
    out.extend_from_slice(ink.as_bytes());
}

fn end_ink(out: &mut Vec<u8>, ink: &str) {
    if !ink.is_empty() {
        out.extend_from_slice(b"\x1b[0m");
    }
}

/// Writes what `f` writes in `ink`.
pub fn colored(out: &mut Vec<u8>, on: bool, ink: &str, f: impl FnOnce(&mut Vec<u8>)) {
    let ink = if on { ink } else { PLAIN };
    start_ink(out, ink);
    f(out);
    end_ink(out, ink);
}

fn lead(out: &mut Vec<u8>, prefix: &str, p: Presentation) {
    if p.initial_tab && !prefix.is_empty() {
        if prefix != " " {
            out.push(prefix.as_bytes()[0]);
        }
        out.push(b'\t');
    } else {
        out.extend_from_slice(prefix.as_bytes());
    }
}

/// Lines `from..to`, their leader and their color.
#[derive(Clone, Copy)]
pub struct Run<'a> {
    pub lines: Lines<'a>,
    pub from: usize,
    pub to: usize,
    pub prefix: &'static str,
    pub ink: &'static str,
}

/// A position in a run. `offset` counts the bytes written of the current line, so that a very long
/// line can cross many buffers.
#[derive(Clone, Copy, Default)]
pub struct Rows {
    done: usize,
    offset: usize,
    column: usize,
}

impl Rows {
    /// Tabs become spaces up to the next multiple of eight columns. After a carriage return the
    /// two-byte leader is written again.
    #[cold]
    fn expand(
        &mut self,
        out: &mut Vec<u8>,
        line: &[u8],
        prefix: &str,
        p: Presentation,
        limit: usize,
    ) {
        let start = self.offset;
        while self.offset < line.len() && (self.offset == start || out.len() < limit) {
            let b = line[self.offset];
            self.offset += 1;
            match b {
                b'\t' => {
                    let n = 8 - self.column % 8;
                    out.extend_from_slice(&b"        "[..n]);
                    self.column += n;
                }
                b'\r' => {
                    out.push(b);
                    self.column = 0;
                    if self.offset < line.len() && prefix.len() > 1 {
                        lead(out, prefix, p);
                    }
                }
                8 => {
                    if self.column > 0 {
                        out.push(b);
                        self.column -= 1;
                    }
                }
                _ => {
                    out.push(b);
                    self.column += usize::from((b' '..127).contains(&b));
                }
            }
        }
    }

    /// Appends lines until the run ends or `out` holds about `limit` bytes. On false the caller
    /// empties `out` and calls again. Without a leader (scripts), no marker follows an unfinished
    /// line.
    pub fn push(&mut self, out: &mut Vec<u8>, r: &Run, p: Presentation, limit: usize) -> bool {
        let limit = limit.max(1);
        let ink = if p.color { r.ink } else { PLAIN };
        let plain = !p.expand_tabs && !p.initial_tab && !p.suppress_blank_empty && ink.is_empty();
        let prefix = r.prefix.as_bytes();
        while r.from + self.done < r.to {
            if out.len() >= limit {
                return false;
            }
            if plain && self.offset == 0 {
                self.done += plain_rows(out, r, self.done, limit);
                if r.from + self.done == r.to {
                    return true;
                }
            }
            let line = r.lines.at(r.from + self.done);
            let body = line.strip_suffix(b"\n").unwrap_or(line);
            if self.offset == 0 {
                start_ink(out, ink);
                if p.suppress_blank_empty && body.is_empty() && !prefix.is_empty() {
                    if prefix[0] != b' ' {
                        out.push(prefix[0]);
                    }
                } else {
                    lead(out, r.prefix, p);
                }
            }
            if p.expand_tabs {
                self.expand(out, body, r.prefix, p, limit);
            } else {
                // At least one byte goes out after a leader.
                let room = limit.saturating_sub(out.len()).max(1);
                let n = room.min(body.len() - self.offset);
                out.extend_from_slice(&body[self.offset..self.offset + n]);
                self.offset += n;
            }
            if self.offset < body.len() {
                return false;
            }
            end_ink(out, ink);
            if body.len() < line.len() {
                out.push(b'\n');
            } else if !prefix.is_empty() {
                out.extend_from_slice(b"\n\\ No newline at end of file\n");
            }
            *self = Rows {
                done: self.done + 1,
                ..Rows::default()
            };
        }
        true
    }
}

/// Copies whole lines with their leaders, as many as fit. Stops before an unfinished line.
fn plain_rows(out: &mut Vec<u8>, r: &Run, skip: usize, limit: usize) -> usize {
    let (data, prefix) = (r.lines.data, r.prefix.as_bytes());
    let starts = &r.lines.starts[r.from + skip..=r.to];
    let count = starts.len() - 1;
    let (first, last) = (starts[0], starts[count]);
    let room = limit - out.len();
    let need = last - first + count * prefix.len();
    out.reserve(need.min(room));
    let mut left = room;
    let mut from = first;
    for (i, end) in starts[1..].iter().enumerate() {
        let line = &data[from..*end];
        let n = line.len() + prefix.len();
        if n > left || line[line.len() - 1] != b'\n' {
            return i;
        }
        match prefix {
            [] => {}
            [one] => out.push(*one),
            more => out.extend_from_slice(more),
        }
        out.extend_from_slice(line);
        left -= n;
        from = *end;
    }
    count
}
