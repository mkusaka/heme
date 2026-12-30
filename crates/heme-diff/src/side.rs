//! `apps/bdiff/side.blood`.
use crate::*;

/// Choose the tab stop nearest the ideal right column (half the page
/// plus half a three-column gutter). Give both sides the smaller width.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Columns {
    pub(crate) width: u64,
    pub(crate) mark: u64,
    pub(crate) right: u64,
    pub(crate) expand: bool,
    pub(crate) color: bool,
}

pub(crate) fn columns_layout(o: &Options) -> Columns {
    let expand = o.presentation.expand_tabs;
    let step: u64 = if expand { 1 } else { 8 };
    let mut right = ((o.width + 3 + step) / (2 * step)) * step;
    let width: u64 = if right > 3 && right < o.width {
        (right - 3).min(o.width - right)
    } else {
        0
    };
    if width == 0 {
        right = o.width;
    }
    Columns {
        width,
        right,
        mark: (right + width - 1) / 2,
        expand,
        color: o.presentation.color,
    }
}

pub(crate) fn pad(out: &mut Bytes, from: u64, to: u64, tabs: bool) {
    let mut pos = from;
    if tabs {
        while pos / 8 < to / 8 {
            rt::push_byte(out, b'\t');
            pos += 8 - pos % 8;
        }
    }
    while pos < to {
        rt::push_byte(out, b' ');
        pos += 1;
    }
}

/// Terminal cell width of one grapheme cluster slice; malformed UTF-8 bytes take one cell.
pub(crate) fn cluster_width(cluster: &[u8]) -> u64 {
    if cluster.len() == 1 && cluster[0] >= 128 {
        return 1;
    }
    match 'try_3: {
        Ok(rt::text::grapheme_width(
            &(match bytes_to_str(cluster) {
                Ok(v) => v,
                Err(e) => break 'try_3 Err(e),
            }),
        ))
    } {
        Ok(v) => v,
        Err(Malformed { .. }) => 1,
    }
}

/// Track both the logical column and the column actually written. A tab
/// can jump past the clip boundary, then a CR or backspace can bring the
/// line back into view. Printable ASCII takes one cell; non-ASCII clusters
/// use `std.text.grapheme_width`, counting each malformed UTF-8 byte as
/// one cell while preserving its raw byte.
pub(crate) fn column(out: &mut Bytes, line: &[u8], origin: u64, layout: Columns) -> u64 {
    let mut x: u64 = 0;
    let mut drawn: u64 = 0;
    let mut i: u64 = 0;
    let n = line.len() as u64;
    while i < n {
        let ch = line[i as usize];
        match ch {
            b'\n' => break,
            b'\r' => {
                rt::push_byte(out, ch);
                pad(out, 0, origin, !layout.expand);
                x = 0;
                drawn = 0;
            }
            8 => {
                if x > 0 {
                    x -= 1;
                    if x < layout.width {
                        if drawn > x {
                            rt::push_byte(out, ch);
                        } else {
                            pad(out, drawn, x, false);
                        }
                        drawn = x;
                    }
                }
            }
            b'\t' => {
                let next = x + 8 - x % 8;
                if x == drawn {
                    if layout.expand {
                        drawn = next.min(layout.width);
                        pad(out, x, drawn, false);
                    } else if next < layout.width {
                        rt::push_byte(out, ch);
                        drawn = next;
                    }
                }
                x = next;
            }
            _ if ch >= b' ' && ch <= b'~' && (i + 1 >= n || line[(i + 1) as usize] < 128) => {
                if x < layout.width {
                    rt::push_byte(out, ch);
                    drawn = x + 1;
                }
                x += 1;
            }
            _ if ch >= b' ' && ch != 127 => {
                let end = rt::text::next_grapheme_bytes(line, i);
                let cluster = &line[i as usize..end as usize];
                let w = cluster_width(cluster);
                if x < layout.width && w <= layout.width - x {
                    rt::push_bytes(out, cluster);
                    if w > 0 {
                        drawn = x + w;
                    }
                }
                x += w;
                i = end;
                continue;
            }
            0 | 11 | 12 => {
                if x < layout.width {
                    rt::push_byte(out, ch);
                }
            }
            _ => {
                if x < layout.width || (x == layout.width && drawn == x) {
                    rt::push_byte(out, ch);
                }
            }
        }
        i += 1;
    }
    drawn
}

pub(crate) fn gutter(a: &[u8], b: &[u8], common: bool) -> u8 {
    if a.is_empty() {
        return if common { b')' } else { b'>' };
    }
    if b.is_empty() {
        return if common { b'(' } else { b'<' };
    }
    if common {
        return b' ';
    }
    if incomplete(a) == incomplete(b) {
        return b'|';
    }
    if incomplete(a) { b'\\' } else { b'/' }
}

pub(crate) fn side_row(out: &mut Bytes, a: &[u8], b: &[u8], common: bool, layout: Columns) {
    let mark = gutter(a, b, common);
    let ink = if !layout.color {
        heme_diff_lib::Ink::Plain
    } else if mark == b'<' {
        heme_diff_lib::Ink::Removed
    } else if mark == b'>' {
        heme_diff_lib::Ink::Added
    } else {
        heme_diff_lib::Ink::Plain
    };
    heme_diff_lib::start_ink(out, ink);
    let mut x = column(out, a, 0, layout);
    if mark != b' ' {
        pad(out, x, layout.mark, !layout.expand);
        rt::push_byte(out, mark);
        x = layout.mark + 1;
    }
    if !b.is_empty() && b[0] != b'\n' {
        pad(out, x, layout.right, !layout.expand);
        let _ = column(out, b, layout.right, layout);
    }
    if (!a.is_empty() && !incomplete(a)) || (!b.is_empty() && !incomplete(b)) {
        rt::push_byte(out, b'\n');
    }
    heme_diff_lib::end_ink(out, ink);
}

#[inline]
pub(crate) fn all_printable(s: &[u8]) -> bool {
    let n = s.len() as u64;
    if n >= 32 {
        let mut i: u64 = 0;
        let lim = n.wrapping_sub(32);
        while i < lim {
            if !U8x32::load(s, i as usize).in_range(32, 126).all() {
                return false;
            }
            i = i.wrapping_add(32);
        }
        return U8x32::load(s, lim as usize).in_range(32, 126).all();
    }
    if n >= 16 {
        let m0 = U8x16::load(s, 0).in_range(32, 126).bitmask();
        let m1 = U8x16::load(s, n.wrapping_sub(16) as usize)
            .in_range(32, 126)
            .bitmask();
        return (m0 & m1) == 0xffff;
    }
    for i in 0u64..n {
        if s[i as usize] < 32 || s[i as usize] > 126 {
            return false;
        }
    }
    true
}

#[inline(always)]
pub(crate) fn spare_copy_col(sw: &mut SpareWriter, src: &[u8]) {
    let n = src.len() as u64;
    if n > 32 && n <= 64 {
        sw.push_bytes(&src[..32]);
        sw.push_bytes(&src[32..n as usize]);
    } else {
        sw.push_bytes(src);
    }
}

#[inline(always)]
pub(crate) fn pad_spare(sw: &mut SpareWriter, from: u64, to: u64, tabs: bool) {
    if from >= to {
        return;
    }
    if tabs && (from >> 3u64) < (to >> 3u64) {
        sw.fill(b'\t', (to >> 3u64).wrapping_sub((from >> 3u64)));
        if (to & 7) > 0 {
            sw.fill(b' ', to & 7);
        }
    } else {
        sw.fill(b' ', to.wrapping_sub(from));
    }
}

pub(crate) fn columns_fast_into(
    sw: &mut SpareWriter,
    a: &[u8],
    b: &[u8],
    left: &[u64],
    right: &[u64],
    i0: u64,
    ae: u64,
    j0: u64,
    end: u64,
    take: u64,
    common: bool,
    layout: Columns,
) -> (u64, u64) {
    let mut i = i0;
    let mut j = j0;
    let tabs = !layout.expand;
    let mut step: u64 = 0;
    while step < take {
        let ni = if i < ae { i.wrapping_add(1) } else { i };
        let nj = if j < end { j.wrapping_add(1) } else { j };
        let sa = &a[left[i as usize] as usize..left[ni as usize] as usize];
        let sb = &b[right[j as usize] as usize..right[nj as usize] as usize];
        if (!sa.is_empty() && sa[(sa.len() as u64).wrapping_sub(1) as usize] != b'\n')
            || (!sb.is_empty() && sb[(sb.len() as u64).wrapping_sub(1) as usize] != b'\n')
        {
            break;
        }
        let na = if !sa.is_empty() {
            (sa.len() as u64).wrapping_sub(1)
        } else {
            0
        };
        let nb = if !sb.is_empty() {
            (sb.len() as u64).wrapping_sub(1)
        } else {
            0
        };
        if !all_printable(&sa[..na as usize]) || !all_printable(&sb[..nb as usize]) {
            break;
        }
        let mark = gutter(sa, sb, common);
        let mut x = na.min(layout.width);
        if x > 0 {
            spare_copy_col(sw, &sa[..x as usize]);
        }
        if mark != b' ' {
            pad_spare(sw, x, layout.mark, tabs);
            sw.push(mark);
            x = layout.mark.wrapping_add(1);
        }
        if nb > 0 {
            pad_spare(sw, x, layout.right, tabs);
            spare_copy_col(sw, &sb[..nb.min(layout.width) as usize]);
        }
        if !sa.is_empty() || !sb.is_empty() {
            sw.push(b'\n');
        }
        i = ni;
        j = nj;
        step = step.wrapping_add(1);
    }
    (i, j)
}

pub(crate) fn columns(
    out: &mut Bytes,
    a: &[u8],
    b: &[u8],
    c: &heme_diff_lib::Comparison,
    ai: u64,
    ae: u64,
    bi: u64,
    be: u64,
    common: bool,
    o: &Options,
) -> Result<(), IoError> {
    if common && o.suppress_common {
        return Ok(());
    }
    let layout = columns_layout(o);
    let mut i = ai;
    let mut j = bi;
    let end = if common && o.left_column { bi } else { be };
    let fast = !layout.color && layout.width > 0 && layout.width <= 4096 && layout.right <= 4096;
    let max_row = if fast {
        layout.right + layout.width + 2
    } else {
        1
    };
    let left = &c.left[..];
    let right = &c.right[..];
    while i < ae || j < end {
        if fast {
            if out.len() as u64 >= BATCH {
                drain(out)?;
            }
            let fit = (BATCH - out.len() as u64) / max_row;
            if fit < 2 && !out.is_empty() {
                drain(out)?;
                continue;
            }
            let take = fit.min((ae - i).max(end - j));
            if take >= 2 {
                let mut done = (i, j);
                let _ = write_spare(out, take * max_row, |sw: &mut SpareWriter| {
                    done = columns_fast_into(
                        sw, a, b, left, right, i, ae, j, end, take, common, layout,
                    );
                });
                let wrote = (done.0 - i).max(done.1 - j);
                i = done.0;
                j = done.1;
                if i >= ae && j >= end {
                    break;
                }
                if wrote == take {
                    continue;
                }
            }
        }
        let ni = if i < ae { i + 1 } else { i };
        let nj = if j < end { j + 1 } else { j };
        side_row(
            out,
            &a[left[i as usize] as usize..left[ni as usize] as usize],
            &b[right[j as usize] as usize..right[nj as usize] as usize],
            common,
            layout,
        );
        i = ni;
        j = nj;
        if out.len() as u64 >= BATCH {
            drain(out)?;
        }
    }
    Ok(())
}
