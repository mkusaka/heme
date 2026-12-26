//! Every output format except the two-column one.
use crate::compare::{Comparison, Hunk};
use crate::options::{Options, Style};
use crate::script::{Edit, Lines, Op};
use crate::sys;

/// Standard output with a buffer. Errors carry the errno.
pub struct Out {
    pub buf: Vec<u8>,
}

impl Out {
    const FLUSH: usize = 256 * 1024;

    pub fn new() -> Out {
        Out { buf: Vec::new() }
    }
    pub fn text(&mut self, s: &str) {
        self.buf.extend_from_slice(s.as_bytes());
    }
    pub fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }
    /// Writes a large buffer; call it between lines.
    pub fn poll(&mut self) -> Result<(), i32> {
        if self.buf.len() >= Self::FLUSH {
            self.flush()
        } else {
            Ok(())
        }
    }
    pub fn flush(&mut self) -> Result<(), i32> {
        let r = sys::write_all(sys::STDOUT, &self.buf);
        self.buf.clear();
        r
    }
}

pub const PLAIN: &str = "";
pub const BOLD: &str = "\x1b[1m";
const CYAN: &str = "\x1b[36m";
pub const RED: &str = "\x1b[31m";
pub const GREEN: &str = "\x1b[32m";

/// Writes what `f` writes in `ink`.
pub fn colored(out: &mut Out, on: bool, ink: &str, f: impl FnOnce(&mut Out)) {
    let on = on && !ink.is_empty();
    if on {
        out.text(ink);
    }
    f(out);
    if on {
        out.text("\x1b[0m");
    }
}

struct Printer<'o> {
    out: &'o mut Out,
    o: &'o Options,
    base: usize,
}

/// Where a run of lines comes from and how it looks.
struct Run<'a> {
    lines: Lines<'a>,
    from: usize,
    to: usize,
    prefix: &'static str,
    ink: &'static str,
}

impl Printer<'_> {
    fn lead(&mut self, prefix: &str) {
        if self.o.initial_tab && !prefix.is_empty() {
            if prefix != " " {
                self.out.text(&prefix[..1]);
            }
            self.out.text("\t");
        } else {
            self.out.text(prefix);
        }
    }

    /// Tabs become spaces up to the next multiple of eight columns. After a carriage return the
    /// two-byte leader is written again.
    fn expanded(&mut self, line: &[u8], prefix: &str) {
        let mut column = 0;
        for (i, b) in line.iter().enumerate() {
            match b {
                b'\t' => {
                    let n = 8 - column % 8;
                    self.out.bytes(&b"        "[..n]);
                    column += n;
                }
                b'\r' => {
                    self.out.bytes(b"\r");
                    column = 0;
                    if i + 1 < line.len() && prefix.len() > 1 {
                        self.lead(prefix);
                    }
                }
                8 => {
                    if column > 0 {
                        self.out.bytes(&[8]);
                        column -= 1;
                    }
                }
                b => {
                    self.out.bytes(&[*b]);
                    column += usize::from((b' '..127).contains(b));
                }
            }
        }
    }

    /// Lines with a leader. Without one (scripts), no marker follows an unfinished line.
    fn rows(&mut self, r: &Run) -> Result<(), i32> {
        for i in r.from..r.to {
            let line = r.lines.at(i);
            let text = line.strip_suffix(b"\n");
            let body = text.unwrap_or(line);
            let color = self.o.color && !r.ink.is_empty();
            if color {
                self.out.text(r.ink);
            }
            if self.o.suppress_blank_empty && body.is_empty() && !r.prefix.is_empty() {
                if !r.prefix.starts_with(' ') {
                    self.out.text(&r.prefix[..1]);
                }
            } else {
                self.lead(r.prefix);
            }
            if self.o.expand_tabs {
                self.expanded(body, r.prefix);
            } else {
                self.out.bytes(body);
            }
            if color {
                self.out.text("\x1b[0m");
            }
            if text.is_some() {
                self.out.text("\n");
            } else if !r.prefix.is_empty() {
                self.out.text("\n\\ No newline at end of file\n");
            }
            self.out.poll()?;
        }
        Ok(())
    }

    /// `first,last`, or the line before an empty range.
    fn range(&mut self, lo: usize, hi: usize, separator: char) {
        let (lo, hi) = (self.base + lo, self.base + hi);
        match hi - lo {
            0 => self.out.text(&lo.to_string()),
            1 => self.out.text(&hi.to_string()),
            _ => self.out.text(&format!("{}{separator}{hi}", lo + 1)),
        }
    }

    fn normal(&mut self, c: &Comparison, h: &Hunk) -> Result<(), i32> {
        let color = self.o.color;
        if color {
            self.out.text(CYAN);
        }
        self.range(h.a0, h.a1, ',');
        self.out.text(command(h));
        self.range(h.b0, h.b1, ',');
        self.out.text(if color { "\x1b[0m\n" } else { "\n" });
        self.rows(&removed(c, h.a0, h.a1, "< "))?;
        if h.a0 < h.a1 && h.b0 < h.b1 {
            self.out.text("---\n");
        }
        self.rows(&added(c, h.b0, h.b1, "> "))
    }

    fn unified(&mut self, c: &Comparison, h: &Hunk) -> Result<(), i32> {
        let base = self.base;
        let side = |lo: usize, hi: usize| match hi - lo {
            0 => format!("{},0", base + lo),
            1 => format!("{}", base + hi),
            n => format!("{},{n}", base + lo + 1),
        };
        let head = format!("@@ -{} +{} @@", side(h.a0, h.a1), side(h.b0, h.b1));
        colored(self.out, self.o.color, CYAN, |out| out.text(&head));
        self.out.text("\n");
        for e in c.parts(h) {
            match e.op {
                Op::Insert => self.rows(&added(c, e.b, e.b + e.b_len, "+"))?,
                Op::Delete => self.rows(&removed(c, e.a, e.a + e.a_len, "-"))?,
                Op::Equal => self.rows(&Run {
                    ink: PLAIN,
                    ..removed(c, e.a, e.a + e.a_len, " ")
                })?,
            }
        }
        Ok(())
    }

    /// The old lines of a hunk, then the new ones. A side without changes shows its range only.
    fn context(&mut self, c: &Comparison, h: &Hunk) -> Result<(), i32> {
        self.out.text("***************\n");
        let parts = c.parts(h);
        for old in [true, false] {
            let color = self.o.color;
            if color {
                self.out.text(CYAN);
            }
            if old {
                self.out.text("*** ");
                self.range(h.a0, h.a1, ',');
                self.out.text(" ****");
            } else {
                self.out.text("--- ");
                self.range(h.b0, h.b1, ',');
                self.out.text(" ----");
            }
            self.out.text(if color { "\x1b[0m\n" } else { "\n" });
            let own = if old { Op::Delete } else { Op::Insert };
            if !parts.iter().any(|e| e.op == own) {
                continue;
            }
            for (k, e) in parts.iter().enumerate() {
                if e.op != own && e.op != Op::Equal {
                    continue;
                }
                // A deletion next to an insertion is a change.
                let partner = |p: Option<&Edit>, op| p.is_some_and(|p| p.op == op);
                let changed = if old {
                    partner(parts.get(k + 1), Op::Insert)
                } else {
                    partner(k.checked_sub(1).map(|k| &parts[k]), Op::Delete)
                };
                let prefix = match e.op {
                    Op::Equal => "  ",
                    _ if changed => "! ",
                    Op::Delete => "- ",
                    Op::Insert => "+ ",
                };
                // Context lines share the color of their side.
                self.rows(&if old {
                    removed(c, e.a, e.a + e.a_len, prefix)
                } else {
                    added(c, e.b, e.b + e.b_len, prefix)
                })?;
            }
        }
        Ok(())
    }

    /// Lines of a script: no leader, no color.
    fn body(&mut self, c: &Comparison, from: usize, to: usize) -> Result<(), i32> {
        self.rows(&Run {
            ink: PLAIN,
            ..added(c, from, to, "")
        })
    }

    fn rcs(&mut self, c: &Comparison, h: &Hunk) -> Result<(), i32> {
        let base = self.base;
        if h.a1 > h.a0 {
            let line = format!("d{} {}\n", base + h.a0 + 1, h.a1 - h.a0);
            self.out.text(&line);
        }
        if h.b1 > h.b0 {
            let line = format!("a{} {}\n", base + h.a1, h.b1 - h.b0);
            self.out.text(&line);
            self.body(c, h.b0, h.b1)?;
        }
        Ok(())
    }

    /// In ed a line with a single `.` ends the input. Such a line is entered as `..` and then
    /// corrected.
    fn ed(&mut self, c: &Comparison, h: &Hunk) -> Result<(), i32> {
        let reverse = self.o.style == Style::Ed;
        if !reverse {
            self.out.text(command(h));
        }
        self.range(h.a0, h.a1, if reverse { ',' } else { ' ' });
        if reverse {
            self.out.text(command(h));
        }
        self.out.text("\n");
        if h.b0 == h.b1 {
            return Ok(());
        }
        let mut first = h.b0;
        if reverse {
            for i in h.b0..h.b1 {
                if c.right().at(i) != b".\n" {
                    continue;
                }
                self.body(c, first, i)?;
                self.out.text("..\n.\ns/.//\n");
                first = i + 1;
                if first == h.b1 {
                    return Ok(());
                }
                self.out.text("a\n");
            }
        }
        self.body(c, first, h.b1)?;
        self.out.text(".\n");
        Ok(())
    }
}

fn command(h: &Hunk) -> &'static str {
    if h.a0 == h.a1 {
        "a"
    } else if h.b0 == h.b1 {
        "d"
    } else {
        "c"
    }
}

fn removed<'c>(c: &'c Comparison, from: usize, to: usize, prefix: &'static str) -> Run<'c> {
    Run {
        lines: c.left(),
        from,
        to,
        prefix,
        ink: RED,
    }
}

fn added<'c>(c: &'c Comparison, from: usize, to: usize, prefix: &'static str) -> Run<'c> {
    Run {
        lines: c.right(),
        from,
        to,
        prefix,
        ink: GREEN,
    }
}

pub fn render(out: &mut Out, c: &Comparison, o: &Options) -> Result<(), i32> {
    if o.style == Style::Columns {
        return crate::columns::render(out, c, o);
    }
    let mut p = Printer {
        out,
        o,
        base: c.base,
    };
    if o.style == Style::Ed {
        // Later lines first, so that line numbers stay valid while the script runs.
        let hunks: Vec<Hunk> = c.hunks().collect();
        return hunks.iter().rev().try_for_each(|h| p.ed(c, h));
    }
    for h in c.hunks() {
        match o.style {
            Style::Normal => p.normal(c, &h)?,
            Style::Unified => p.unified(c, &h)?,
            Style::Context => p.context(c, &h)?,
            Style::ForwardEd => p.ed(c, &h)?,
            Style::Rcs => p.rcs(c, &h)?,
            Style::Ed | Style::Columns => {}
        }
        p.out.poll()?;
    }
    Ok(())
}

/// A name as GNU diff quotes it in the C locale.
pub fn quote(out: &mut Out, name: &[u8]) {
    out.text("\"");
    for b in name {
        match b {
            b'\n' => out.text("\\n"),
            b'\r' => out.text("\\r"),
            b'\t' => out.text("\\t"),
            7 => out.text("\\a"),
            8 => out.text("\\b"),
            11 => out.text("\\v"),
            12 => out.text("\\f"),
            b'"' | b'\\' => out.bytes(&[b'\\', *b]),
            b' '..127 => out.bytes(&[*b]),
            b => out.text(&format!("\\{b:03o}")),
        }
    }
    out.text("\"");
}
