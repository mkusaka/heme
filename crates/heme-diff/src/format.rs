//! `apps/bdiff/format.blood`.
use crate::*;

/// Bound pending stdout even when a single line spans many batches.
/// All paths propagate errors, including the final partial batch.
pub(crate) const BATCH: u64 = 262144;

pub(crate) fn drain(out: &mut Bytes) -> Result<(), IoError> {
    if !out.is_empty() {
        emit_bytes(out)?;
        out.clear();
    };
    Ok(())
}

pub(crate) fn rows(
    out: &mut Bytes,
    d: &[u8],
    starts: &[u64],
    from: u64,
    to: u64,
    prefix: &str,
    ink: heme_diff_lib::Ink,
    p: heme_diff_lib::Presentation,
) -> Result<(), IoError> {
    let mut writer = heme_diff_lib::Rows::new();
    while !writer.push(out, d, starts, from, to, prefix, ink, p, BATCH) {
        drain(out)?;
    }
    Ok(())
}

/// An empty range names the line before it. A single line has no end field.
pub(crate) fn push_range(out: &mut Bytes, lo: u64, hi: u64, separator: u8) {
    rt::bytes::bytes_::push_u64(out, if lo == hi { lo } else { lo + 1 });
    if hi - lo > 1 {
        rt::push_byte(out, separator);
        rt::bytes::bytes_::push_u64(out, hi);
    }
}

pub(crate) fn command(h: heme_diff_lib::Section) -> u8 {
    if h.a0 == h.a1 {
        b'a'
    } else if h.b0 == h.b1 {
        b'd'
    } else {
        b'c'
    }
}

pub(crate) fn normal(
    out: &mut Bytes,
    a: &[u8],
    b: &[u8],
    c: &heme_diff_lib::Comparison,
    h: heme_diff_lib::Section,
    base: u64,
    p: heme_diff_lib::Presentation,
) -> Result<(), IoError> {
    if p.color {
        heme_diff_lib::start_ink(out, heme_diff_lib::Ink::Range);
    }
    push_range(out, base + h.a0, base + h.a1, b',');
    rt::push_byte(out, command(h));
    push_range(out, base + h.b0, base + h.b1, b',');
    if p.color {
        heme_diff_lib::end_ink(out, heme_diff_lib::Ink::Range);
    }
    rt::push_byte(out, b'\n');
    rows(
        out,
        a,
        &c.left,
        h.a0,
        h.a1,
        "< ",
        heme_diff_lib::Ink::Removed,
        p,
    )?;
    if h.a0 < h.a1 && h.b0 < h.b1 {
        rt::push_bytes(out, "---\n".as_bytes());
    }
    rows(
        out,
        b,
        &c.right,
        h.b0,
        h.b1,
        "> ",
        heme_diff_lib::Ink::Added,
        p,
    )
}

pub(crate) fn unified(
    out: &mut Bytes,
    a: &[u8],
    b: &[u8],
    c: &heme_diff_lib::Comparison,
    h: heme_diff_lib::Section,
    base: u64,
    p: heme_diff_lib::Presentation,
) -> Result<(), IoError> {
    let mut writer = heme_diff_lib::Unified::new();
    while !writer.push(out, a, b, c, h, base, p, BATCH) {
        drain(out)?;
    }
    Ok(())
}

/// Context patches print the old side first, then the new. A pure
/// addition/deletion leaves the opposite header but no body.
pub(crate) fn context_side(
    out: &mut Bytes,
    data: &[u8],
    starts: &[u64],
    edits: &[heme_diff_lib::Edit],
    h: heme_diff_lib::Section,
    base: u64,
    p: heme_diff_lib::Presentation,
    op: heme_diff_lib::EditOp,
) -> Result<(), IoError> {
    let old = matches!(op, heme_diff_lib::EditOp::Delete);
    if p.color {
        heme_diff_lib::start_ink(out, heme_diff_lib::Ink::Range);
    }
    if old {
        rt::push_bytes(out, "*** ".as_bytes());
        push_range(out, base + h.a0, base + h.a1, b',');
        rt::push_bytes(out, " ****".as_bytes());
    } else {
        rt::push_bytes(out, "--- ".as_bytes());
        push_range(out, base + h.b0, base + h.b1, b',');
        rt::push_bytes(out, " ----".as_bytes());
    }
    if p.color {
        heme_diff_lib::end_ink(out, heme_diff_lib::Ink::Range);
    }
    rt::push_byte(out, b'\n');
    let visible = 'find_3: {
        for i in h.from..h.to {
            if edits[i as usize].op == op {
                break 'find_3 true;
            }
        }
        false
    };
    if !visible {
        return Ok(());
    }
    let ink = if old {
        heme_diff_lib::Ink::Removed
    } else {
        heme_diff_lib::Ink::Added
    };
    for k in 0..h.parts() {
        let e = h.part(edits, k);
        if e.op != op && e.op != heme_diff_lib::EditOp::Equal {
            continue;
        }
        let pos = if old { e.a_start } else { e.b_start };
        let n = if old { e.a_len } else { e.b_len };
        let prefix: &str = if matches!(e.op, heme_diff_lib::EditOp::Equal) {
            "  "
        } else if old {
            &(if h.from + k < h.to
                && matches!(
                    edits[(h.from + k) as usize].op,
                    heme_diff_lib::EditOp::Insert
                )
            {
                "! "
            } else {
                "- "
            })
        } else {
            &(if k > 1
                && matches!(
                    edits[(h.from + k - 2) as usize].op,
                    heme_diff_lib::EditOp::Delete
                )
            {
                "! "
            } else {
                "+ "
            })
        };
        rows(out, data, starts, pos, pos + n, prefix, ink, p)?;
    }
    Ok(())
}

/// Script bodies have no leaders, colors or missing-newline markers.
pub(crate) fn body(
    out: &mut Bytes,
    b: &[u8],
    starts: &[u64],
    lo: u64,
    hi: u64,
    p: heme_diff_lib::Presentation,
) -> Result<(), IoError> {
    if lo == hi {
        return Ok(());
    }
    if !p.expand_tabs {
        let data = &b[starts[lo as usize] as usize..starts[hi as usize] as usize];
        if data.len() as u64 >= BATCH {
            drain(out)?;
            rt::sys::stdio::write_out(data)
        } else {
            rt::push_bytes(out, data);
            Ok(())
        }
    } else {
        rows(out, b, starts, lo, hi, "", heme_diff_lib::Ink::Plain, p)
    }
}

pub(crate) fn rcs(
    out: &mut Bytes,
    b: &[u8],
    starts: &[u64],
    h: heme_diff_lib::Section,
    base: u64,
    p: heme_diff_lib::Presentation,
) -> Result<(), IoError> {
    if h.a1 > h.a0 {
        rt::push_byte(out, b'd');
        rt::bytes::bytes_::push_u64(out, base + h.a0 + 1);
        rt::push_byte(out, b' ');
        rt::bytes::bytes_::push_u64(out, h.a1 - h.a0);
        rt::push_byte(out, b'\n');
    }
    if h.b1 > h.b0 {
        rt::push_byte(out, b'a');
        rt::bytes::bytes_::push_u64(out, base + h.a1);
        rt::push_byte(out, b' ');
        rt::bytes::bytes_::push_u64(out, h.b1 - h.b0);
        rt::push_byte(out, b'\n');
        body(out, b, starts, h.b0, h.b1, p)?;
    };
    Ok(())
}

/// In ed a line containing just `.` ends input mode. Insert `..`, leave
/// input mode, remove the extra character, then resume only if necessary.
pub(crate) fn ed(
    out: &mut Bytes,
    b: &[u8],
    starts: &[u64],
    h: heme_diff_lib::Section,
    base: u64,
    o: &Options,
) -> Result<(), IoError> {
    let reverse = matches!(o.style, Style::Ed);
    if !reverse {
        rt::push_byte(out, command(h));
    }
    push_range(
        out,
        base + h.a0,
        base + h.a1,
        if reverse { b',' } else { b' ' },
    );
    if reverse {
        rt::push_byte(out, command(h));
    }
    rt::push_byte(out, b'\n');
    if h.b0 == h.b1 {
        return Ok(());
    }
    let mut first = h.b0;
    if reverse {
        for i in h.b0..h.b1 {
            if !rt::bytes::eq(
                &b[starts[i as usize] as usize..starts[(i + 1) as usize] as usize],
                b".\n",
            ) {
                continue;
            }
            body(out, b, starts, first, i, o.presentation)?;
            rt::push_bytes(out, "..\n.\ns/.//\n".as_bytes());
            first = i + 1;
            if first == h.b1 {
                return Ok(());
            }
            rt::push_bytes(out, "a\n".as_bytes());
            if out.len() as u64 >= BATCH {
                drain(out)?;
            }
        }
    }
    body(out, b, starts, first, h.b1, o.presentation)?;
    rt::push_bytes(out, ".\n".as_bytes());
    Ok(())
}

/// Only reverse-ed requires storing hunk positions; its line data still
/// comes straight from the inputs. All other formats consume hunks once.
pub(crate) fn render(
    out: &mut Bytes,
    a: &[u8],
    b: &[u8],
    c: &heme_diff_lib::Comparison,
    o: &Options,
    base: u64,
) -> Result<(), IoError> {
    let mut at: u64 = 0;
    let mut ai: u64 = 0;
    let mut bi: u64 = 0;
    let mut backwards: Vec<heme_diff_lib::Section> = Vec::new();
    while let Some(h) = c.next(a, b, o.margin(), &mut at) {
        match o.style {
            Style::Normal => normal(out, a, b, c, h, base, o.presentation)?,
            Style::Unified => unified(out, a, b, c, h, base, o.presentation)?,
            Style::Context => {
                rt::push_bytes(out, "***************\n".as_bytes());
                context_side(
                    out,
                    a,
                    &c.left,
                    &c.edits,
                    h,
                    base,
                    o.presentation,
                    heme_diff_lib::EditOp::Delete,
                )?;
                context_side(
                    out,
                    b,
                    &c.right,
                    &c.edits,
                    h,
                    base,
                    o.presentation,
                    heme_diff_lib::EditOp::Insert,
                )?;
            }
            Style::Ed => backwards.push(h),
            Style::ForwardEd => ed(out, b, &c.right, h, base, o)?,
            Style::Rcs => rcs(out, b, &c.right, h, base, o.presentation)?,
            Style::Columns => {
                columns(out, a, b, c, ai, h.a0, bi, h.b0, true, o)?;
                columns(out, a, b, c, h.a0, h.a1, h.b0, h.b1, false, o)?;
                ai = h.a1;
                bi = h.b1;
            }
        }
        if out.len() as u64 >= BATCH {
            drain(out)?;
        }
    }
    if matches!(o.style, Style::Columns) {
        columns(
            out,
            a,
            b,
            c,
            ai,
            c.left.len() as u64 - 1,
            bi,
            c.right.len() as u64 - 1,
            true,
            o,
        )?;
    }
    for k in 0..backwards.len() as u64 {
        ed(
            out,
            b,
            &c.right,
            backwards[(backwards.len() as u64 - k - 1) as usize],
            base,
            o,
        )?;
        if out.len() as u64 >= BATCH {
            drain(out)?;
        }
    }
    drain(out)
}
