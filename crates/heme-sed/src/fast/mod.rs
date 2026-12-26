//! Whole-buffer plans for common scripts. They print exactly what the VM prints.
//!
//! A plan sees blocks of whole lines and answers with new text, or says that the block can be
//! written as it is. Blocks that keep their length are edited where they are.
mod chain;
mod filter;
mod pipeline;
mod plan;
pub mod slice;
mod subst;
pub mod translit;

use crate::err::Res;
use crate::io::{Output, Reader};
use crate::regex::Regex;
use crate::script::Script;
use crate::simd::each_byte;
use crate::vm::{Mode, Outcome};
use memchr::{memchr, memmem::Finder, memrchr};

#[cfg(test)]
pub use plan::SliceOp;
pub use plan::{Plan, plan};

/// Larger estimates of the output size are not reserved up front.
const SPARE_LIMIT: usize = 4 << 20;
/// Slack behind the text in the slab, for stores of whole blocks.
const PAD: usize = 64;

/// What the plans carry from one block to the next.
pub struct State {
    sep: u8,
    posix: bool,
    /// The last line printed had no separator, and owes it to whatever comes next.
    owed: bool,
    quit: Option<u8>,
    /// Nothing more is printed from this file.
    stop: bool,
    line: u64,
    /// `N;s/\n/x/`: the first line of a pair is already out.
    pair_open: bool,
    /// The block ended with the first line of a pair, kept in `Buffers::a`.
    pair_saved: bool,
    /// `/a/,/b/`: a range is open.
    in_range: bool,
}

/// Reused between blocks.
#[derive(Default)]
pub struct Buffers {
    /// Output built by appending.
    stage: Vec<u8>,
    a: Vec<u8>,
    b: Vec<u8>,
    /// Output written through a slice; only as many bytes as `Text::Slab` says are text.
    slab: Vec<u8>,
}

/// Where the output of a block is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Text {
    Stage,
    /// The block itself.
    Same,
    Slab(usize),
}

impl State {
    /// Every line of the block is printed: settle what the previous file still owes.
    fn begin(&mut self, stage: &mut Vec<u8>) {
        if std::mem::take(&mut self.owed) {
            stage.push(self.sep);
        }
    }

    fn end(&mut self, data: &[u8]) {
        self.owed = data.last().is_some_and(|b| *b != self.sep);
    }

    /// Prints lines as they are.
    fn lines(&mut self, stage: &mut Vec<u8>, data: &[u8]) {
        if !data.is_empty() {
            self.begin(stage);
            stage.extend_from_slice(data);
            self.end(data);
        }
    }

    /// Prints one pattern space.
    fn pattern(&mut self, stage: &mut Vec<u8>, parts: [&[u8]; 2], terminated: bool) {
        self.begin(stage);
        stage.extend_from_slice(parts[0]);
        stage.extend_from_slice(parts[1]);
        if terminated {
            stage.push(self.sep);
        }
        self.owed = !terminated;
    }

    /// The whole block is printed unchanged.
    fn same(&mut self, stage: &mut Vec<u8>, data: &[u8]) -> Text {
        if stage.is_empty() && !self.owed {
            self.end(data);
            return Text::Same;
        }
        self.lines(stage, data);
        Text::Stage
    }
}

/// Makes the slab hold `len` bytes of text plus slack.
fn slab(buf: &mut Vec<u8>, len: usize) -> &mut [u8] {
    if buf.len() < len + PAD {
        buf.resize(len + PAD, 0);
    }
    buf
}

/// The largest output worth reserving for `n` bytes of input.
fn spare_limit(n: usize) -> usize {
    (n.saturating_mul(8).saturating_add(65536)).min(SPARE_LIMIT)
}

/// `n` plus `each` bytes for each of `count` matches, unless that is too much to reserve.
fn spare(n: usize, count: usize, each: usize) -> Option<usize> {
    if each == 0 {
        return (n <= SPARE_LIMIT).then_some(n);
    }
    let total = count.checked_mul(each)?.checked_add(n)?;
    (total <= spare_limit(n)).then_some(total)
}

fn line_begin(data: &[u8], at: usize, sep: u8) -> usize {
    memrchr(sep, &data[..at]).map_or(0, |p| p + 1)
}

/// The end of the line holding `at`, without its separator.
fn line_end(data: &[u8], at: usize, sep: u8) -> usize {
    memchr(sep, &data[at..]).map_or(data.len(), |p| at + p)
}

/// The position after the separator at `end`, if there is one.
fn past(data: &[u8], end: usize) -> usize {
    (end + 1).min(data.len())
}

/// Whether `next_candidate` can pass over lines without looking at each of them.
fn can_jump(re: &Regex, sep: u8) -> bool {
    re.has_block_form() || jump_literal(re, sep).is_some()
}

fn jump_literal(re: &Regex, sep: u8) -> Option<&Finder<'static>> {
    re.required.as_ref().filter(|f| !f.needle().contains(&sep))
}

/// A line without its separator, and whether it surely matches.
#[derive(Clone, Copy)]
struct Candidate {
    start: usize,
    end: usize,
    sure: bool,
}

/// The next line at or after `from` (a line start) that the regex may match.
fn next_candidate(re: &mut Regex, data: &[u8], from: usize, sep: u8) -> Res<Option<Candidate>> {
    if from >= data.len() {
        return Ok(None);
    }
    let line = |at, sure| Candidate {
        start: line_begin(data, at, sep),
        end: line_end(data, at, sep),
        sure,
    };
    if let Some(f) = jump_literal(re, sep) {
        return Ok(f.find(&data[from..]).map(|p| line(from + p, false)));
    }
    if !re.has_block_form() {
        return Ok(Some(Candidate {
            start: from,
            end: line_end(data, from, sep),
            sure: false,
        }));
    }
    let hit = re.block_form()?.find_at(data, from)?;
    // An empty hit past the final separator is on no line at all.
    let hit = hit.filter(|h| h.lo < data.len() || data.last() != Some(&sep));
    Ok(hit.map(|h| line(h.lo, true)))
}

/// The next line at or after `from` (a line start) that the regex matches, as `(start, end)`
/// without the separator.
fn next_line(re: &mut Regex, data: &[u8], from: usize, sep: u8) -> Res<Option<(usize, usize)>> {
    let mut from = from;
    while let Some(c) = next_candidate(re, data, from, sep)? {
        if c.sure || re.is_match(&data[c.start..c.end])? {
            return Ok(Some((c.start, c.end)));
        }
        from = c.end + 1;
    }
    Ok(None)
}

fn process(
    s: &mut Script,
    plan: &Plan,
    data: &mut [u8],
    st: &mut State,
    bufs: &mut Buffers,
) -> Res<Text> {
    match plan {
        Plan::LiteralChain => Ok(chain::run(s, data, st, bufs)),
        Plan::Translit(shift) => Ok(translit::run(&s.luts[0], *shift, data, st, bufs)),
        Plan::Filter { re, keep } => {
            filter::lines(&mut s.regexes[*re], *keep, data, st, &mut bufs.stage)
        }
        Plan::Range { re, keep } => {
            let (a, b) = (re[0], re[1]);
            filter::range(&mut s.regexes, [a, b], *keep, data, st, &mut bufs.stage)
        }
        Plan::Slice { op, from, to } => Ok(slice::run(*op, *from, *to, data, st, bufs)),
        Plan::Subst(i) => subst::run(s, *i, data, st, bufs),
        Plan::AddressedSubst { sub, re, negated } => {
            subst::addressed(s, *sub, *re, *negated, data, st, bufs)
        }
        Plan::Pipeline => pipeline::run(s, data, st, bufs),
        Plan::PairJoin(i) => {
            let text = s.substs[*i].plain().unwrap();
            pipeline::join(text, data, st, bufs);
            Ok(Text::Stage)
        }
        Plan::Identity { twice } => Ok(slice::identity(*twice, data, st, bufs)),
    }
}

pub fn run(
    s: &mut Script,
    plan: &Plan,
    mode: Mode,
    mut reader: Reader,
    out: &mut Output,
) -> Res<Outcome> {
    let mut st = State {
        sep: mode.sep,
        posix: mode.posix,
        owed: false,
        quit: None,
        stop: false,
        line: 0,
        pair_open: false,
        pair_saved: false,
        in_range: false,
    };
    let mut bufs = Buffers::default();
    let mut current = usize::MAX;
    reader.anonymous = true;
    while let Some((data, file)) = reader.read_block()? {
        if mode.separate && file != current {
            st.line = 0;
            st.in_range = false;
        }
        current = file;
        match process(s, plan, data, &mut st, &mut bufs)? {
            Text::Same => out.write(data)?,
            Text::Slab(n) => out.write(&bufs.slab[..n])?,
            Text::Stage => {
                out.write(&bufs.stage)?;
                bufs.stage.clear();
            }
        }
        if out.closed || st.quit.is_some() {
            break;
        }
        if std::mem::take(&mut st.stop) {
            reader.skip_file();
        }
    }
    if let Plan::PairJoin(_) = plan {
        pipeline::join_end(&mut st, &mut bufs);
        out.write(&bufs.stage)?;
    }
    out.flush()?;
    let failed = reader.failed;
    Ok(Outcome {
        code: match st.quit {
            _ if out.closed => 0,
            Some(c) if c != 0 => c,
            _ if failed => 2,
            _ => 0,
        },
        quit: st.quit.is_some() && !out.closed,
        failed,
    })
}
