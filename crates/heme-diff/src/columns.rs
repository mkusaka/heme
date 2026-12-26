//! `-y`: both files side by side.
use crate::compare::Comparison;
use crate::options::Options;
use crate::render::{GREEN, Out, PLAIN, RED, colored};

struct Layout {
    /// Columns for each side.
    width: usize,
    /// Column of the change mark.
    mark: usize,
    /// First column of the right side.
    right: usize,
    expand: bool,
}

impl Layout {
    /// The right side starts at the tab stop nearest to the middle, and both sides get the width
    /// of the smaller one.
    fn new(o: &Options) -> Layout {
        let step = if o.expand_tabs { 1 } else { 8 };
        let mut right = (o.width + 3 + step) / (2 * step) * step;
        let width = if right > 3 && right < o.width {
            (right - 3).min(o.width - right)
        } else {
            0
        };
        if width == 0 {
            right = o.width;
        }
        Layout {
            width,
            mark: ((right + width).max(1) - 1) / 2,
            right,
            expand: o.expand_tabs,
        }
    }
}

/// Moves from column `from` to column `to`, with tabs if allowed.
fn pad(out: &mut Out, mut from: usize, to: usize, tabs: bool) {
    if tabs {
        while from / 8 < to / 8 {
            out.text("\t");
            from += 8 - from % 8;
        }
    }
    while from < to {
        out.text(" ");
        from += 1;
    }
}

/// Writes one side, cut to its width, and returns the column reached. The cursor of the text can
/// be past the cut and come back with a carriage return or a backspace.
fn side(out: &mut Out, line: &[u8], origin: usize, l: &Layout) -> usize {
    let (mut at, mut drawn) = (0, 0);
    for b in line {
        match b {
            b'\n' => break,
            b'\r' => {
                out.text("\r");
                pad(out, 0, origin, !l.expand);
                (at, drawn) = (0, 0);
            }
            8 => {
                if at > 0 {
                    at -= 1;
                    if at < l.width {
                        if drawn > at {
                            out.bytes(&[8]);
                        } else {
                            pad(out, drawn, at, false);
                        }
                        drawn = at;
                    }
                }
            }
            b'\t' => {
                let next = at + 8 - at % 8;
                if at == drawn {
                    if l.expand {
                        drawn = next.min(l.width);
                        pad(out, at, drawn, false);
                    } else if next < l.width {
                        out.text("\t");
                        drawn = next;
                    }
                }
                at = next;
            }
            b' '..=b'~' => {
                if at < l.width {
                    out.bytes(&[*b]);
                    drawn = at + 1;
                }
                at += 1;
            }
            0 | 11 | 12 => {
                if at < l.width {
                    out.bytes(&[*b]);
                }
            }
            b => {
                if at <= l.width {
                    out.bytes(&[*b]);
                    drawn = at;
                }
            }
        }
    }
    drawn
}

/// The mark between two lines; an absent line is empty.
fn mark(a: &[u8], b: &[u8], common: bool) -> &'static str {
    let ends = |d: &[u8]| d.ends_with(b"\n");
    match (a.is_empty(), b.is_empty()) {
        (true, _) if common => ")",
        (true, _) => ">",
        (_, true) if common => "(",
        (_, true) => "<",
        _ if common => " ",
        _ if ends(a) == ends(b) => "|",
        _ if ends(b) => "\\",
        _ => "/",
    }
}

fn row(out: &mut Out, a: &[u8], b: &[u8], common: bool, l: &Layout, color: bool) {
    let mark = mark(a, b, common);
    let ink = match mark {
        "<" => RED,
        ">" => GREEN,
        _ => PLAIN,
    };
    colored(out, color, ink, |out| {
        let mut at = side(out, a, 0, l);
        if mark != " " {
            pad(out, at, l.mark, !l.expand);
            out.text(mark);
            at = l.mark + 1;
        }
        if !b.is_empty() && b[0] != b'\n' {
            pad(out, at, l.right, !l.expand);
            side(out, b, l.right, l);
        }
        if a.ends_with(b"\n") || b.ends_with(b"\n") {
            out.text("\n");
        }
    });
}

pub fn render(out: &mut Out, c: &Comparison, o: &Options) -> Result<(), i32> {
    let l = Layout::new(o);
    let (left, right) = (c.left(), c.right());
    let mut block = |a: (usize, usize), b: (usize, usize), common: bool| {
        if common && o.suppress_common {
            return Ok(());
        }
        let b = if common && o.left_column {
            (b.0, b.0)
        } else {
            b
        };
        for k in 0..(a.1 - a.0).max(b.1 - b.0) {
            let line = |lines: &crate::script::Lines, (from, to): (usize, usize)| {
                let i = from + k;
                if i < to {
                    lines.at(i).to_vec()
                } else {
                    Vec::new()
                }
            };
            row(out, &line(&left, a), &line(&right, b), common, &l, o.color);
            out.poll()?;
        }
        Ok(())
    };
    let (mut ai, mut bi) = (0, 0);
    for h in c.hunks() {
        block((ai, h.a0), (bi, h.b0), true)?;
        block((h.a0, h.a1), (h.b0, h.b1), false)?;
        (ai, bi) = (h.a1, h.b1);
    }
    block((ai, left.len()), (bi, right.len()), true)
}
