//! Line-number slices, and copying or doubling every line.
use super::plan::SliceOp;
use super::{Buffers, SPARE_LIMIT, State, Text, each_byte, slab};
use crate::simd::{block, copy_wild, eq};
use memchr::memchr_iter;

/// Lines in the data; the last one may lack its separator.
pub fn count_lines(data: &[u8], sep: u8) -> u64 {
    let n = memchr_iter(sep, data).count() as u64;
    n + u64::from(data.last().is_some_and(|b| *b != sep))
}

/// The offset just past the `want`-th separator, or the end of the data when there are fewer.
fn skip_lines(data: &[u8], want: u64, sep: u8) -> usize {
    if want == 0 {
        return 0;
    }
    let (mut at, mut left) = (0, want);
    while let Some(b) = block(data, at) {
        let mut m = eq(b, sep);
        let n = u64::from(m.count_ones());
        if n < left {
            left -= n;
            at += 64;
            continue;
        }
        for _ in 1..left {
            m &= m - 1;
        }
        return at + m.trailing_zeros() as usize + 1;
    }
    let nth = usize::try_from(left - 1).ok();
    nth.and_then(|n| memchr_iter(sep, &data[at..]).nth(n))
        .map_or(data.len(), |p| at + p + 1)
}

pub fn run(
    op: SliceOp,
    from: u64,
    to: u64,
    data: &[u8],
    st: &mut State,
    bufs: &mut Buffers,
) -> Text {
    let stage = &mut bufs.stage;
    let lines = count_lines(data, st.sep);
    // The block holds lines `first..=last`.
    let (first, last) = (st.line + 1, st.line + lines);
    st.line = last;
    match op {
        SliceOp::Quit(code) => {
            if from > last {
                return st.same(stage, data);
            }
            st.quit = Some(code);
            if from >= first {
                st.begin(stage);
                let end = skip_lines(data, from - first + 1, st.sep);
                stage.extend_from_slice(&data[..end]);
                // `q` gives an unterminated line its separator.
                if data[end - 1] != st.sep {
                    stage.push(st.sep);
                }
            }
            Text::Stage
        }
        SliceOp::Print => {
            if to <= last {
                st.stop = true;
            }
            if from <= last && to >= first {
                let start = skip_lines(data, from.saturating_sub(first), st.sep);
                let end = if to < last {
                    start + skip_lines(&data[start..], to - from.max(first) + 1, st.sep)
                } else {
                    data.len()
                };
                st.lines(stage, &data[start..end]);
            }
            Text::Stage
        }
        SliceOp::Delete => {
            if last < from || first > to {
                return st.same(stage, data);
            }
            let start = skip_lines(data, from.saturating_sub(first), st.sep);
            st.lines(stage, &data[..start]);
            if to < last {
                let gone = to - from.max(first) + 1;
                let end = start + skip_lines(&data[start..], gone, st.sep);
                st.lines(stage, &data[end..]);
            }
            Text::Stage
        }
    }
}

pub fn identity(twice: bool, data: &[u8], st: &mut State, bufs: &mut Buffers) -> Text {
    if !twice {
        return st.same(&mut bufs.stage, data);
    }
    st.begin(&mut bufs.stage);
    st.end(data);
    let (sep, n) = (st.sep, data.len());
    if !bufs.stage.is_empty() || n > (SPARE_LIMIT - 1) / 2 {
        for l in data.split_inclusive(|b| *b == sep) {
            bufs.stage.extend_from_slice(l);
            if l.last() != Some(&sep) {
                bufs.stage.push(sep);
            }
            bufs.stage.extend_from_slice(l);
        }
        return Text::Stage;
    }
    let dst = slab(&mut bufs.slab, 2 * n + 1);
    let (mut start, mut op) = (0, 0);
    each_byte(data, 0, sep, |p| {
        let len = p + 1 - start;
        op = copy_wild(dst, op, data, start, len);
        op = copy_wild(dst, op, data, start, len);
        start = p + 1;
    });
    if start < n {
        op = copy_wild(dst, op, data, start, n - start);
        dst[op] = sep;
        op = copy_wild(dst, op + 1, data, start, n - start);
    }
    Text::Slab(op)
}
