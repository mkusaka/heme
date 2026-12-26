//! `/re/d`, `-n /re/p` and literal ranges.
use super::{State, Text, line_begin, line_end, next_line, past};
use crate::err::Res;
use crate::regex::Regex;
use crate::simd::{block, eq};

/// Collects the printed or dropped lines, joining neighbours into one copy.
struct Record<'a> {
    data: &'a [u8],
    stage: &'a mut Vec<u8>,
    /// Print the recorded lines, or everything else.
    keep: bool,
    /// The recorded lines not yet written, or where the text to copy starts.
    start: usize,
    end: usize,
    any: bool,
}

impl<'a> Record<'a> {
    fn new(data: &'a [u8], keep: bool, stage: &'a mut Vec<u8>) -> Self {
        Self {
            data,
            stage,
            keep,
            start: 0,
            end: 0,
            any: false,
        }
    }

    fn add(&mut self, from: usize, to: usize) {
        if self.keep {
            if !self.any {
                self.start = from;
            } else if from != self.end {
                self.stage
                    .extend_from_slice(&self.data[self.start..self.end]);
                self.start = from;
            }
            self.end = to;
        } else {
            if !self.any {
                self.stage.reserve(self.data.len());
            }
            self.stage.extend_from_slice(&self.data[self.start..from]);
            self.start = to;
        }
        self.any = true;
    }

    /// `st` owes nothing and the stage was empty when the record began.
    fn finish(self, st: &mut State) -> Text {
        if self.keep {
            self.stage
                .extend_from_slice(&self.data[self.start..self.end]);
        } else if self.any {
            self.stage.extend_from_slice(&self.data[self.start..]);
        } else {
            return st.same(self.stage, self.data);
        }
        if !self.stage.is_empty() {
            st.end(self.stage);
        }
        Text::Stage
    }
}

/// `/^literal/`: one mask marks the line starts, another the first byte of the literal.
fn prefix(lit: &[u8], sep: u8, out: &mut Record) {
    let data = out.data;
    let (mut at, mut after_sep) = (0, 1);
    while let Some(b) = block(data, at) {
        let seps = eq(b, sep);
        let mut starts = (seps << 1 | after_sep) & eq(b, lit[0]);
        after_sep = seps >> 63;
        let mut next = at + 64;
        while starts != 0 {
            let bit = starts.trailing_zeros();
            starts &= starts - 1;
            let start = at + bit as usize;
            if !data[start..].starts_with(lit) {
                continue;
            }
            let rest = seps & (!0 << bit);
            if rest != 0 {
                out.add(start, at + rest.trailing_zeros() as usize + 1);
                continue;
            }
            // The line runs past this block: go on right after it.
            next = past(data, line_end(data, start, sep));
            out.add(start, next);
            after_sep = 1;
            break;
        }
        at = next;
    }
    let mut start = if after_sep == 1 {
        at
    } else {
        past(data, line_end(data, at.min(data.len()), sep))
    };
    while start < data.len() {
        let end = past(data, line_end(data, start, sep));
        if data[start..].starts_with(lit) {
            out.add(start, end);
        }
        start = end;
    }
}

/// Prints the lines whose match equals `keep`.
pub fn lines(
    re: &mut Regex,
    keep: bool,
    data: &[u8],
    st: &mut State,
    stage: &mut Vec<u8>,
) -> Res<Text> {
    let sep = st.sep;
    if st.owed {
        // Something has to go out first, and only if a line is printed at all.
        let mut from = 0;
        while let Some((start, end)) = next_line(re, data, from, sep)? {
            let end = past(data, end);
            st.lines(stage, &data[if keep { start..end } else { from..start }]);
            from = end;
        }
        if !keep {
            st.lines(stage, &data[from..]);
        }
        return Ok(Text::Stage);
    }
    let mut out = Record::new(data, keep, stage);
    if let Some(lit) = re.shape.prefix.as_ref().filter(|l| !l.contains(&sep)) {
        prefix(lit, sep, &mut out);
        return Ok(out.finish(st));
    }
    let mut from = 0;
    while let Some((start, end)) = next_line(re, data, from, sep)? {
        from = past(data, end);
        out.add(start, from);
    }
    Ok(out.finish(st))
}

/// `/a/,/b/`: jumps from one end of a range to the other.
pub fn range(
    regexes: &mut [Regex],
    ends: [usize; 2],
    keep: bool,
    data: &[u8],
    st: &mut State,
    stage: &mut Vec<u8>,
) -> Res<Text> {
    let (mut pos, mut kept, mut any) = (0, 0, false);
    while pos < data.len() {
        let open = st.in_range;
        let re = regexes[ends[usize::from(open)]].block_form()?;
        let Some(hit) = re.find_at(data, pos)? else {
            break;
        };
        let end = past(data, line_end(data, hit.hi, st.sep));
        // The first line belongs to the range, and so does the last one.
        let cut = if open {
            end
        } else {
            line_begin(data, hit.lo, st.sep)
        };
        if open == keep {
            st.lines(stage, &data[kept..cut]);
        }
        kept = cut;
        st.in_range = !open;
        any = true;
        pos = end;
    }
    if st.in_range == keep {
        if !any {
            return Ok(st.same(stage, data));
        }
        st.lines(stage, &data[kept..]);
    }
    Ok(Text::Stage)
}
