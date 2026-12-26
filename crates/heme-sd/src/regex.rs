//! Replacement for general patterns: a flat DFA finds the matches, and the Pike VM settles the
//! order of alternatives and the groups.
use crate::buf::Buf;
use crate::needle::FAST_SPARE_LIMIT;
use crate::replace::{CapPart, Found, StreamMeta};
use crate::simd::{Padded, copy_wild};
use heme_regex::{
    Captures, Matcher, Pike, PikeWork, Scratch, Span, captures_bytes, find_first_bytes, utf8_step,
};
use std::cell::RefCell;

pub struct Regex {
    pub matcher: Matcher,
    /// Set when alternatives may make a match shorter than the DFA says.
    pub choice_pike: Option<Pike>,
    /// Only names the whole match.
    pub template: Vec<CapPart>,
    pub meta: StreamMeta,
}

pub struct RegexCap {
    pub matcher: Matcher,
    pub pike: Pike,
    pub work: RefCell<PikeWork>,
    pub parts: Vec<CapPart>,
    pub tpl_len: usize,
    /// A literal every match starts with, for patterns without a DFA.
    pub lead: Vec<u8>,
    pub meta: StreamMeta,
    /// `LIT(...)LIT` with one group: the lengths of the literals. The group is the match without
    /// them, so only the match itself has to be found.
    pub cap1_wrap: Option<(usize, usize)>,
}

/// Reused from one input to the next.
pub struct ReplaceScratch {
    spans: Vec<Span>,
    raw: Vec<Span>,
    regex: Scratch,
}

impl Default for ReplaceScratch {
    fn default() -> Self {
        Self {
            spans: vec![],
            raw: vec![],
            regex: Scratch::new(),
        }
    }
}

/// The place after an empty match: one character further, or past the end.
fn step_empty(d: &[u8], pos: usize) -> usize {
    if pos >= d.len() {
        return d.len() + 1;
    }
    pos + utf8_step(d, pos).unwrap_or(1)
}

/// Skips an empty match right after `last_end`; otherwise the match counts. Either way `at`
/// moves on.
#[inline]
fn accept_match(d: &[u8], sp: Span, last_end: &mut Option<usize>, at: &mut usize) -> bool {
    let empty = sp.lo == sp.hi;
    *at = if empty { step_empty(d, sp.lo) } else { sp.hi };
    if empty && *last_end == Some(sp.hi) {
        return false;
    }
    *last_end = Some(sp.hi);
    true
}

/// Goes through the spans the DFA found, and leaves them when the ordered engine disagrees.
#[derive(Clone, Copy, Default)]
pub struct DfaResync {
    idx: usize,
    at: usize,
    last_end: Option<usize>,
    resync: bool,
}

enum DfaStep {
    Done,
    /// Search from here with the Pike VM.
    Direct(usize),
    Candidate(Span),
}

impl DfaResync {
    /// The next place to look at. After a disagreement, patterns that do not look around are
    /// searched again with the DFA until its answer is one of `spans`; others go to the Pike VM.
    #[inline]
    fn next(&mut self, m: &Matcher, spans: &[Span], span_local: bool, d: &[u8]) -> DfaStep {
        if self.at > d.len() {
            return DfaStep::Done;
        }
        while self.idx < spans.len() && spans[self.idx].lo < self.at {
            self.idx += 1;
        }
        if !self.resync {
            let Some(s) = spans.get(self.idx) else {
                return DfaStep::Done;
            };
            self.idx += 1;
            return DfaStep::Candidate(*s);
        }
        if !span_local {
            return DfaStep::Direct(self.at);
        }
        let Some(s) = m.find_bytes_at(d, self.at) else {
            return DfaStep::Done;
        };
        while self.idx < spans.len() && spans[self.idx].lo < s.lo {
            self.idx += 1;
        }
        if spans.get(self.idx) == Some(&s) {
            self.idx += 1;
            self.resync = false;
        }
        DfaStep::Candidate(s)
    }

    /// Whether `sp` counts. `candidate` is the end the DFA gave.
    #[inline]
    fn accept(&mut self, d: &[u8], sp: Span, candidate: Option<usize>) -> bool {
        let ok = accept_match(d, sp, &mut self.last_end, &mut self.at);
        self.resync |= candidate.is_some_and(|hi| !ok || sp.hi < hi);
        ok
    }

    #[inline]
    pub fn next_capture(
        &mut self,
        m: &Matcher,
        spans: &[Span],
        span_local: bool,
        pike: &Pike,
        work: &mut PikeWork,
        d: &[u8],
    ) -> Option<(Span, Captures)> {
        loop {
            let (from, candidate) = match self.next(m, spans, span_local, d) {
                DfaStep::Done => return None,
                DfaStep::Direct(at) => (at, None),
                DfaStep::Candidate(s) => (s.lo, Some(s.hi)),
            };
            let cap = captures_bytes(pike, work, d, from)?;
            let sp = cap.get(0).unwrap_or(Span { lo: from, hi: from });
            if self.accept(d, sp, candidate) {
                return Some((sp, cap));
            }
        }
    }
}

pub fn find_dfa_spans_into(m: &Matcher, d: &[u8], max: u64, sc: &mut Scratch, out: &mut Vec<Span>) {
    out.clear();
    if max == 1 {
        out.extend(m.find_bytes_at_scratch(d, 0, sc));
    } else {
        m.find_all_bytes_into_scratch(d, sc, out);
    }
}

/// The matches in priority order, while the DFA still finds the places to look at.
fn collect_choice_spans_into(r: &Regex, pike: &Pike, d: &[u8], max: u64, sc: &mut ReplaceScratch) {
    let ReplaceScratch { spans, raw, regex } = sc;
    spans.clear();
    find_dfa_spans_into(&r.matcher, d, max, regex, raw);
    if raw.is_empty() {
        return;
    }
    let mut work = pike.work();
    let mut st = DfaResync::default();
    let span_local = r.meta.span_local;
    while max == 0 || (spans.len() as u64) < max {
        let (found, candidate) = match st.next(&r.matcher, raw, span_local, d) {
            DfaStep::Done => break,
            DfaStep::Direct(at) => (find_first_bytes(pike, &mut work, d, at), None),
            DfaStep::Candidate(c) if span_local => {
                let sub = find_first_bytes(pike, &mut work, &d[c.lo..c.hi], 0);
                let moved = sub.map(|s| Span {
                    lo: c.lo + s.lo,
                    hi: c.lo + s.hi,
                });
                (moved, Some(c.hi))
            }
            DfaStep::Candidate(c) => (find_first_bytes(pike, &mut work, d, c.lo), Some(c.hi)),
        };
        let Some(sp) = found else { break };
        if st.accept(d, sp, candidate) {
            spans.push(sp);
        }
    }
}

/// Collects rewritten text. The buffer is only touched once there is a match.
struct Writer<'a> {
    d: &'a [u8],
    out: &'a mut Buf,
    /// Extra room to reserve at the first match.
    extra: usize,
    done: usize,
    count: u64,
}

impl<'a> Writer<'a> {
    fn new(d: &'a [u8], out: &'a mut Buf, extra: usize) -> Self {
        Self {
            d,
            out,
            extra,
            done: 0,
            count: 0,
        }
    }

    /// Copies the text before a match.
    #[inline(always)]
    fn hit(&mut self, sp: Span) {
        if self.count == 0 {
            self.out.clear();
            self.out.reserve(self.d.len() + self.extra);
        }
        self.count += 1;
        self.out.push(&self.d[self.done..sp.lo]);
        self.done = sp.hi;
    }

    fn finish(self) -> u64 {
        if self.count > 0 {
            self.out.push(&self.d[self.done..]);
        }
        self.count
    }
}

/// The whole match and literals.
#[inline(always)]
fn push_template(template: &[CapPart], d: &[u8], sp: Span, mut push: impl FnMut(&[u8])) {
    for p in template {
        push(match p {
            CapPart::Literal(t) => t,
            CapPart::Group(_) => &d[sp.lo..sp.hi],
        });
    }
}

#[inline]
fn push_cap_parts(parts: &[CapPart], d: &[u8], cap: &Captures, mut push: impl FnMut(&[u8])) {
    for p in parts {
        match p {
            CapPart::Literal(t) => push(t),
            CapPart::Group(g) => {
                if let Some(s) = cap.get(*g) {
                    push(&d[s.lo..s.hi]);
                }
            }
        }
    }
}

impl Regex {
    fn collect_spans(&self, d: &[u8], max: u64, sc: &mut ReplaceScratch) {
        if let Some(pike) = &self.choice_pike {
            return collect_choice_spans_into(self, pike, d, max, sc);
        }
        find_dfa_spans_into(&self.matcher, d, max, &mut sc.regex, &mut sc.spans);
        if max > 0 {
            sc.spans
                .truncate(usize::try_from(max).unwrap_or(usize::MAX));
        }
    }

    /// Without a match `out` keeps what it had.
    pub fn replace_into(&self, d: &[u8], max: u64, sc: &mut ReplaceScratch, out: &mut Buf) -> u64 {
        let m = &self.matcher;
        if self.choice_pike.is_none()
            && self.meta.span_local
            && m.has_flat_dfa()
            && !m.teddy_is_full()
        {
            let mut w = Writer::new(d, out, 0);
            let (mut at, mut last_end) = (0, None);
            while at <= d.len()
                && (max == 0 || w.count < max)
                && let Some(sp) = m.find_bytes_at(d, at)
            {
                if accept_match(d, sp, &mut last_end, &mut at) {
                    w.hit(sp);
                    push_template(&self.template, d, sp, |t| w.out.push(t));
                }
            }
            return w.finish();
        }
        self.collect_spans(d, max, sc);
        let spans = &sc.spans[..];
        if spans.is_empty() {
            return 0;
        }
        let (mut literal, mut whole) = (0, 0);
        for p in &self.template {
            match p {
                CapPart::Literal(t) => literal += t.len(),
                CapPart::Group(_) => whole += 1,
            }
        }
        let matched: usize = spans.iter().map(|s| s.hi - s.lo).sum();
        let exact = d.len() - matched + spans.len() * literal + whole * matched;
        let single = match &self.template[..] {
            [] => Some(&b""[..]),
            [CapPart::Literal(t)] => Some(&t[..]),
            _ => None,
        };
        if exact <= FAST_SPARE_LIMIT
            && let Some(text) = single.filter(|t| t.len() <= 32)
        {
            let (dst, text) = (out.room(exact), Padded::new(text));
            let (mut at, mut op) = (0, 0);
            for sp in spans {
                op = copy_wild(dst, op, d, at, sp.lo - at);
                op = text.emit(dst, op);
                at = sp.hi;
            }
            op = copy_wild(dst, op, d, at, d.len() - at);
            out.filled(op);
            return spans.len() as u64;
        }
        let mut w = Writer::new(d, out, exact.saturating_sub(d.len()));
        for sp in spans {
            w.hit(*sp);
            push_template(&self.template, d, *sp, |t| w.out.push(t));
        }
        w.finish()
    }

    /// Leaves the matches in `out`, whose memory goes to `sc` for the next input.
    pub fn spans(&self, d: &[u8], max: u64, sc: &mut ReplaceScratch, out: &mut Vec<Span>) {
        self.collect_spans(d, max, sc);
        std::mem::swap(&mut sc.spans, out);
    }

    pub fn push_repl(&self, d: &[u8], sp: Span, out: &mut Vec<u8>) {
        push_template(&self.template, d, sp, |t| out.extend_from_slice(t));
    }
}

impl RegexCap {
    /// Calls `f` with every match of a pattern without a DFA.
    fn each_ordered(&self, d: &[u8], max: u64, mut f: impl FnMut(Span, Captures)) {
        let mut work = self.work.borrow_mut();
        let (mut at, mut last_end, mut count) = (0, None, 0);
        while at <= d.len() && (max == 0 || count < max) {
            let from = if self.lead.is_empty() {
                at
            } else {
                match memchr::memmem::find(&d[at..], &self.lead) {
                    Some(p) => at + p,
                    None => return,
                }
            };
            let Some(cap) = captures_bytes(&self.pike, &mut work, d, from) else {
                return;
            };
            let sp = cap.get(0).unwrap_or(Span { lo: from, hi: from });
            if accept_match(d, sp, &mut last_end, &mut at) {
                count += 1;
                f(sp, cap);
            }
        }
    }

    /// Calls `f` with every match along the spans the DFA finds.
    fn each_resync(
        &self,
        d: &[u8],
        max: u64,
        span_local: bool,
        sc: &mut ReplaceScratch,
        mut f: impl FnMut(Span, Captures),
    ) {
        find_dfa_spans_into(&self.matcher, d, max, &mut sc.regex, &mut sc.spans);
        if sc.spans.is_empty() {
            return;
        }
        let mut work = self.work.borrow_mut();
        let (mut st, mut count) = (DfaResync::default(), 0);
        while (max == 0 || count < max)
            && let Some((sp, cap)) = st.next_capture(
                &self.matcher,
                &sc.spans,
                span_local,
                &self.pike,
                &mut work,
                d,
            )
        {
            count += 1;
            f(sp, cap);
        }
    }

    /// Without a match `out` keeps what it had. With a DFA the Pike VM only sees the match,
    /// unless the pattern looks around it.
    pub fn replace_into(&self, d: &[u8], max: u64, sc: &mut ReplaceScratch, out: &mut Buf) -> u64 {
        let mut w = Writer::new(d, out, self.tpl_len * 4);
        if !self.matcher.has_flat_dfa() {
            self.each_ordered(d, max, |sp, cap| {
                w.hit(sp);
                push_cap_parts(&self.parts, d, &cap, |t| w.out.push(t));
            });
            return w.finish();
        }
        if !self.meta.span_local {
            self.each_resync(d, max, false, sc, |sp, cap| {
                w.hit(sp);
                push_cap_parts(&self.parts, d, &cap, |t| w.out.push(t));
            });
            return w.finish();
        }
        let mut work = self.work.borrow_mut();
        let (mut at, mut last_end) = (0, None);
        while at <= d.len()
            && (max == 0 || w.count < max)
            && let Some(cur) = self.matcher.find_bytes_at(d, at)
        {
            let wrap = self.cap1_wrap.filter(|(a, b)| cur.hi - cur.lo >= a + b);
            if let Some((pre, suf)) = wrap {
                if accept_match(d, cur, &mut last_end, &mut at) {
                    w.hit(cur);
                    for p in &self.parts {
                        w.out.push(match p {
                            CapPart::Literal(t) => t,
                            CapPart::Group(0) => &d[cur.lo..cur.hi],
                            CapPart::Group(_) => &d[cur.lo + pre..cur.hi - suf],
                        });
                    }
                }
                continue;
            }
            let sub = &d[cur.lo..cur.hi];
            let Some(cap) = captures_bytes(&self.pike, &mut work, sub, 0) else {
                break;
            };
            let s = cap.get(0).unwrap_or(Span { lo: 0, hi: 0 });
            let sp = Span {
                lo: cur.lo + s.lo,
                hi: cur.lo + s.hi,
            };
            if accept_match(d, sp, &mut last_end, &mut at) {
                w.hit(sp);
                push_cap_parts(&self.parts, sub, &cap, |t| w.out.push(t));
            }
        }
        w.finish()
    }

    pub fn captures(&self, d: &[u8], max: u64, sc: &mut ReplaceScratch, found: &mut Found) {
        let add = |sp, cap| {
            found.spans.push(sp);
            found.caps.push(cap);
        };
        if self.matcher.has_flat_dfa() {
            self.each_resync(d, max, self.meta.span_local, sc, add);
        } else {
            self.each_ordered(d, max, add);
        }
    }

    pub fn push_repl(&self, d: &[u8], cap: &Captures, out: &mut Vec<u8>) {
        push_cap_parts(&self.parts, d, cap, |t| out.extend_from_slice(t));
    }
}
