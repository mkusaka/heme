//! The engines behind FIND, and the one place that applies, previews or streams with them.
use crate::buf::Buf;
use crate::class::{ClassAscii, ClassRange};
use crate::litchain::LitChain;
use crate::literal::{Fixed, LineLit, has_ks_utf8, replace_empty_needle};
use crate::pivot::Pivot;
use crate::regex::{Regex, RegexCap, ReplaceScratch};
use heme_regex::{Captures, Refused, Span};
use memchr::memrchr;

#[derive(Clone, Copy)]
pub struct Flags {
    pub ignore_case: bool,
    pub whole_word: bool,
    pub multiline: bool,
    pub dot_all: bool,
}

impl Default for Flags {
    fn default() -> Self {
        Self {
            ignore_case: false,
            whole_word: false,
            multiline: true,
            dot_all: false,
        }
    }
}

/// A piece of a replacement template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapPart {
    Literal(Vec<u8>),
    /// 0 is the whole match.
    Group(usize),
}

/// How a pattern may be applied to a part of the input.
#[derive(Clone, Copy)]
pub struct StreamMeta {
    /// Whole lines can be rewritten on their own.
    pub line_safe: bool,
    /// Leave the final newline out, so `$` and empty matches fall before it.
    pub strip_nl: bool,
    pub can_match_empty: bool,
    /// The text around a match has no say in it.
    pub span_local: bool,
}

#[derive(Debug)]
pub enum Error {
    Regex(Refused),
    Template(Refused),
}

pub enum Engine {
    Fixed(Box<Fixed>),
    /// `fallback` handles text with the characters that `has_ks_utf8` looks for, when the needle
    /// holds a `k` or an `s`.
    FixedCi {
        lit: Box<Fixed>,
        fallback: Option<Box<Regex>>,
    },
    LineLit(Box<LineLit>),
    ClassRange(ClassRange),
    ClassAscii(Box<ClassAscii>),
    PivotPair(Box<Pivot>),
    /// The classes hold `\w` or `\d`: the pivot is right for ASCII text only.
    PivotAscii(Box<Pivot>, Box<RegexCap>),
    LitChain(Box<LitChain>),
    Regex(Box<Regex>),
    RegexCap(Box<RegexCap>),
}

/// Buffers and state that last from one chunk to the next.
#[derive(Default)]
pub struct Scratch {
    pub buf: Buf,
    pub hits: Vec<usize>,
    pub prev_word: bool,
    pub regex: ReplaceScratch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamRes {
    pub count: u64,
    /// How much of the input is done with.
    pub consumed: usize,
    /// The result is in `Scratch::buf`, not in the input itself.
    pub used_out: bool,
    pub set_pending_eof: bool,
}

impl StreamRes {
    /// The result is the first `consumed` bytes of the input, as they are now.
    pub fn passed(count: u64, consumed: usize) -> Self {
        Self {
            count,
            consumed,
            ..Self::default()
        }
    }

    pub fn written(count: u64, consumed: usize) -> Self {
        Self {
            used_out: count > 0,
            ..Self::passed(count, consumed)
        }
    }
}

/// Matches for a preview. Engines that can find the groups again leave `caps` empty.
#[derive(Default)]
pub struct Found {
    pub spans: Vec<Span>,
    pub caps: Vec<Captures>,
}

#[inline(always)]
pub fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The end of the last whole line, or everything at the end of the input. The first `no_nl_to`
/// bytes are known to hold no newline.
fn line_chunk_end(d: &[u8], eof: bool, no_nl_to: usize) -> Option<usize> {
    if eof {
        return Some(d.len());
    }
    memrchr(b'\n', &d[no_nl_to..]).map(|p| no_nl_to + p + 1)
}

fn step_pivot_chunk(p: &Pivot, d: &mut [u8], max: u64, work: &mut Scratch) -> StreamRes {
    if let Some(with) = p.swap {
        return StreamRes::passed(p.patch_byte(d, with, max), d.len());
    }
    StreamRes::written(p.replace_into(d, max, &mut work.buf), d.len())
}

impl Engine {
    pub fn can_stream(&self) -> bool {
        match self {
            Self::Fixed(f) => !f.needle.is_empty(),
            Self::Regex(r) => r.meta.line_safe,
            Self::RegexCap(r) => r.meta.line_safe,
            _ => true,
        }
    }

    pub fn can_match_empty(&self) -> bool {
        match self {
            Self::Fixed(f) => f.needle.is_empty(),
            Self::Regex(r) => r.meta.can_match_empty,
            Self::RegexCap(r) => r.meta.can_match_empty,
            _ => false,
        }
    }

    /// Edits the input itself when every replacement is as long as its match. `None` when the
    /// engine cannot do that.
    pub fn try_patch_in_place(&self, d: &mut [u8], max: u64) -> Option<u64> {
        match self {
            Self::Fixed(f) => f.patch(d, max),
            Self::FixedCi { lit, fallback } if fallback.is_none() || !has_ks_utf8(d) => {
                lit.patch(d, max)
            }
            Self::LineLit(l) => l.patch(d, max, &mut vec![]),
            Self::PivotPair(p) => p.swap.map(|with| p.patch_byte(d, with, max)),
            Self::PivotAscii(p, _) if d.is_ascii() => p.swap.map(|with| p.patch_byte(d, with, max)),
            _ => None,
        }
    }

    /// Rewrites as much of `d` as does not depend on what follows. The first `no_nl_to` bytes are
    /// known to hold no newline, and at most `max` matches are replaced (0 for all).
    pub fn step_stream_chunk(
        &self,
        d: &mut [u8],
        eof: bool,
        no_nl_to: usize,
        max: u64,
        work: &mut Scratch,
    ) -> StreamRes {
        match self {
            Self::Fixed(f) => return f.step(d, eof, max, work),
            Self::FixedCi {
                lit,
                fallback: None,
            } => return lit.step(d, eof, max, work),
            _ => {}
        }
        let Some(end) = line_chunk_end(d, eof, no_nl_to) else {
            return StreamRes::default();
        };
        let d = &mut d[..end];
        let meta = match self {
            Self::Regex(r) => Some(r.meta),
            Self::RegexCap(r) => Some(r.meta),
            _ if d.is_empty() => return StreamRes::default(),
            _ => None,
        };
        if let Some(meta) = meta {
            let strip = !eof && meta.strip_nl && end > 0;
            let count = self.apply_into(&d[..end - usize::from(strip)], max, work);
            if count > 0 && strip {
                work.buf.push(b"\n");
            }
            return StreamRes {
                set_pending_eof: strip && meta.can_match_empty,
                ..StreamRes::written(count, end)
            };
        }
        match self {
            Self::PivotPair(p) => step_pivot_chunk(p, d, max, work),
            Self::PivotAscii(p, _) if d.is_ascii() => step_pivot_chunk(p, d, max, work),
            _ => match self.try_patch_in_place(d, max) {
                Some(count) => StreamRes::passed(count, end),
                None => StreamRes::written(self.apply_into(d, max, work), end),
            },
        }
    }

    /// Rewrites the whole of `d` into `work.buf`, which keeps what it had when nothing matches.
    fn apply_into(&self, d: &[u8], max: u64, work: &mut Scratch) -> u64 {
        let Scratch {
            buf: out,
            hits,
            regex: sc,
            ..
        } = work;
        match self {
            Self::Fixed(f) if f.needle.is_empty() => {
                replace_empty_needle(d, &f.repl, max, Some(out), &mut vec![])
            }
            Self::Fixed(f) => f.replace_into(d, max, hits, out),
            Self::FixedCi { lit, fallback } => match fallback {
                Some(r) if has_ks_utf8(d) => r.replace_into(d, max, sc, out),
                _ => lit.replace_into(d, max, hits, out),
            },
            Self::LineLit(l) => l.replace_into(d, max, hits, out),
            Self::LitChain(l) => l.replace_into(d, max, out),
            Self::ClassRange(c) => c.replace_into(d, max, out),
            Self::ClassAscii(c) => c.replace_into(d, max, out),
            Self::PivotPair(p) => p.replace_into(d, max, out),
            Self::PivotAscii(p, _) if d.is_ascii() => p.replace_into(d, max, out),
            Self::PivotAscii(_, r) | Self::RegexCap(r) => r.replace_into(d, max, sc, out),
            Self::Regex(r) => r.replace_into(d, max, sc, out),
        }
    }

    /// Replaces up to `max` matches (0 for all) from left to right. Without a match `work.buf`
    /// is left alone.
    pub fn replace_bytes(&self, d: &[u8], max: u64, work: &mut Scratch) -> u64 {
        self.apply_into(d, max, work)
    }

    /// Puts the matches in `found`, whose memory is reused from one input to the next.
    pub fn preview(&self, d: &[u8], max: u64, work: &mut Scratch, found: &mut Found) {
        let Scratch {
            hits, regex: sc, ..
        } = work;
        found.caps.clear();
        let spans = &mut found.spans;
        spans.clear();
        match self {
            Self::Fixed(f) if f.needle.is_empty() => {
                replace_empty_needle(d, b"", max, None, spans);
            }
            Self::Fixed(f) => f.spans(d, max, hits, spans),
            Self::FixedCi { lit, fallback } => match fallback {
                Some(r) if has_ks_utf8(d) => r.spans(d, max, sc, spans),
                _ => lit.spans(d, max, hits, spans),
            },
            Self::LineLit(l) => l.spans(d, max, hits, spans),
            Self::LitChain(l) => l.spans(d, max, spans),
            Self::ClassRange(c) => c.spans(d, max, spans),
            Self::ClassAscii(c) => c.spans(d, max, spans),
            Self::PivotPair(p) => p.spans(d, max, spans),
            Self::PivotAscii(p, _) if d.is_ascii() => p.spans(d, max, spans),
            Self::PivotAscii(_, r) | Self::RegexCap(r) => r.captures(d, max, sc, found),
            Self::Regex(r) => r.spans(d, max, sc, spans),
        }
    }

    /// Appends the replacement of match `i` of a preview of `d`.
    pub fn push_repl(&self, d: &[u8], found: &Found, i: usize, out: &mut Vec<u8>) {
        let sp = found.spans[i];
        match self {
            Self::Fixed(f) | Self::FixedCi { lit: f, .. } => out.extend_from_slice(&f.repl),
            Self::LineLit(l) => out.extend_from_slice(&l.repl),
            Self::ClassRange(c) => out.extend_from_slice(&c.repl),
            Self::ClassAscii(c) => out.extend_from_slice(&c.repl),
            Self::PivotAscii(_, r) if !found.caps.is_empty() => {
                r.push_repl(d, &found.caps[i], out);
            }
            Self::PivotPair(p) | Self::PivotAscii(p, _) => p.push_repl(d, sp, out),
            Self::LitChain(l) => l.push_repl(d, sp, out),
            Self::Regex(r) => r.push_repl(d, sp, out),
            Self::RegexCap(r) => r.push_repl(d, &found.caps[i], out),
        }
    }
}
