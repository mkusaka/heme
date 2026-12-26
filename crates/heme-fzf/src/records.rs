//! Finding the matching lines of the input, and putting them in order.
use crate::fuzzy::masks::{Bits, Key, Masks, Part, Wide, find};
use crate::fuzzy::scan::{Task, has_cr, line_start};
use crate::fuzzy::{Hit, Matcher, Needle};
use crate::plan::{Lead, Plan};
use crate::query::{Kind, Term};
use crate::units::bonus;
use std::cmp::Ordering;

/// Inputs from this size and this number of lines on are searched by several threads.
const PARALLEL_BYTES: usize = 2 * 1024 * 1024;
const PARALLEL_LINES: usize = 65_536;
/// Hits that are collected before anything else happens with them.
pub const BATCH: usize = 4096;

/// Best first: the score, then the shorter line, then the earlier one.
fn order(a: &Hit, b: &Hit) -> Ordering {
    let rest = || (a.len(), a.start).cmp(&(b.len(), b.start));
    b.score.cmp(&a.score).then_with(rest)
}

/// A hit whose maximum is the worst one.
struct Worst(Hit);

impl PartialEq for Worst {
    fn eq(&self, o: &Worst) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for Worst {}
impl PartialOrd for Worst {
    fn partial_cmp(&self, o: &Worst) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Worst {
    fn cmp(&self, o: &Worst) -> Ordering {
        order(&self.0, &o.0)
    }
}

/// All hits, or the best ones up to a limit in a heap.
enum Kept {
    All(Vec<Hit>),
    Best(std::collections::BinaryHeap<Worst>, usize),
}

impl Kept {
    fn new(limit: Option<usize>, bytes: usize) -> Kept {
        match limit {
            None => Kept::All(Vec::with_capacity((bytes / 64).min(BATCH))),
            Some(n) => Kept::Best(Default::default(), n),
        }
    }
    fn push(&mut self, hit: Hit) {
        match self {
            Kept::All(hits) => hits.push(hit),
            Kept::Best(heap, limit) if heap.len() < *limit => heap.push(Worst(hit)),
            Kept::Best(heap, _) => {
                if let Some(mut worst) = heap.peek_mut()
                    && hit.score >= worst.0.score
                    && order(&hit, &worst.0).is_lt()
                {
                    *worst = Worst(hit);
                }
            }
        }
    }
    fn finish(self) -> Vec<Hit> {
        match self {
            Kept::All(hits) => hits,
            Kept::Best(heap, _) => heap.into_iter().map(|w| w.0).collect(),
        }
    }
}

pub struct Search<'a> {
    pub text: &'a [u8],
    pub plan: &'a Plan,
    pub separator: u8,
}

impl Search<'_> {
    /// Adds hits of `from..to` to `out`, about a batch of them. Returns where to go on.
    pub fn batch(
        &self,
        m: &mut Matcher,
        from: usize,
        to: usize,
        scored: bool,
        max: usize,
        out: &mut Vec<Hit>,
    ) -> usize {
        let to = to.min(self.text.len());
        if from >= to || max > 0 && out.len() >= max {
            return from;
        }
        let groups = &self.plan.query.groups;
        let (group, final_score) = match self.plan.lead {
            Lead::Only => (0, true),
            Lead::Group { group, scored } => (group, scored),
            Lead::None => return self.all_groups(m, from, to, scored, max, out),
        };
        let term = &groups[group][0];
        let task = Task {
            separator: self.separator,
            scored: scored && final_score,
            skip: self.plan.skip,
            plain: term.plain,
            max: if groups.len() == 1 { max } else { BATCH },
        };
        let first = out.len();
        let next = if term.kind == Kind::Fuzzy {
            m.scan(&term.needle, self.text, from, to, &task, out)
        } else {
            self.scan_edge(term, from, to, &task, out)
        };
        if groups.len() == 1 {
            return next;
        }
        // The other groups decide.
        let done = if final_score || !scored {
            Some(group)
        } else {
            None
        };
        let mut kept = first;
        for i in first..out.len() {
            let mut hit = out[i];
            if let Some(rest) = self.score_groups(m, hit.start, hit.end(), scored, done) {
                hit.score += rest;
                out[kept] = hit;
                kept += 1;
                if kept - first == max {
                    let next = hit.start + hit.raw_len() + 1;
                    out.truncate(kept);
                    return next.min(to);
                }
            }
        }
        out.truncate(kept);
        next
    }

    /// Applies every group to every line that has the skip byte.
    fn all_groups(
        &self,
        m: &mut Matcher,
        from: usize,
        to: usize,
        scored: bool,
        max: usize,
        out: &mut Vec<Hit>,
    ) -> usize {
        let separator = Key::exact(self.separator);
        let mut next = from;
        while next < to {
            let (mut start, mut seen) = (next, next);
            if let Some(skip) = self.plan.skip {
                let Some(at) = find(self.text, start, to, skip.key) else {
                    return to;
                };
                start = line_start(self.text, start, at, self.separator);
                seen = at;
            }
            let end = find(self.text, seen, to, separator).unwrap_or(to);
            next = to.min(end + 1);
            let cr = end < to && has_cr(self.text, start, end, self.separator);
            let line = (start, end - usize::from(cr));
            let score = match &self.plan.query.groups[..] {
                [group] if let [term] = &group[..] => {
                    let line = &self.text[line.0..line.1];
                    if scored {
                        term.score(m, line)
                    } else {
                        (term.is_in(line) != term.negate).then_some(0)
                    }
                }
                _ => self.score_groups(m, line.0, line.1, scored, None),
            };
            if let Some(score) = score {
                out.push(Hit::new(start, line.1 - line.0, cr, score));
                if out.len() == max {
                    break;
                }
            }
        }
        next
    }

    /// The sum of the scores of the matching terms, or `None` when a group does not match. `done`
    /// is a group that matches for sure and does not count.
    fn score_groups(
        &self,
        m: &mut Matcher,
        start: usize,
        end: usize,
        scored: bool,
        done: Option<usize>,
    ) -> Option<i64> {
        let groups = &self.plan.query.groups;
        let line = &self.text[start..end];
        // One look at a short line answers for most terms, whether they match.
        let part = (line.len() < 64 && start + 64 <= self.text.len())
            .then(|| Wide::at(self.text, start).within(u64::before(line.len())));
        let plain = part.is_some_and(|p| !p.non_ascii());
        let seen = |t: &Term| {
            part.is_some() && t.needle.ascii && matches!(t.kind, Kind::Fuzzy | Kind::Exact)
        };
        let sure = |t: &Term| seen(t) && (plain || !t.needle.folds_wide);
        let others = || {
            let all = groups.iter().enumerate();
            all.filter(|(g, _)| Some(*g) != done).map(|(_, g)| g)
        };
        if let Some(part) = part {
            let maybe = |t: &Term| !sure(t) || has(t, line, part);
            let rejected = |group: &Vec<Term>| match &group[..] {
                [term] if term.negate => {
                    term.kind == Kind::Exact && sure(term) && has(term, line, part)
                }
                terms => !terms.iter().any(|t| t.negate || maybe(t)),
            };
            if others().any(rejected) {
                return None;
            }
        }
        // What a line must not have is cheaper than a score.
        for group in others() {
            if let [term] = &group[..]
                && term.negate
                && !(term.kind == Kind::Exact && sure(term))
                && term.is_in(line)
            {
                return None;
            }
        }
        let mut total = 0;
        for group in others() {
            if let [term] = &group[..]
                && (term.negate || !scored && sure(term))
            {
                continue;
            }
            total += group.iter().find_map(|t| match part {
                _ if t.negate || !scored => (t.is_in(line) != t.negate).then_some(0),
                Some(part) if t.kind == Kind::Fuzzy && t.needle.ascii => {
                    m.score_loaded(&t.needle, line, part)
                }
                _ => t.score(m, line),
            })?;
        }
        Some(total)
    }

    /// Looks for a term at the edges of lines, or for a substring, in the whole text at once.
    fn scan_edge(
        &self,
        term: &Term,
        from: usize,
        to: usize,
        task: &Task,
        out: &mut Vec<Hit>,
    ) -> usize {
        match term.kind {
            Kind::Prefix | Kind::Suffix => self.scan_lines(term, from, to, task, out),
            _ if term.plain => self.scan_substring(&term.needle, from, to, task, out),
            _ => {
                let separator = Key::exact(self.separator);
                let mut next = from;
                while next < to && (task.max == 0 || out.len() < task.max) {
                    let start = next;
                    let end = find(self.text, start, to, separator).unwrap_or(to);
                    next = to.min(end + 1);
                    let cr = end < to && has_cr(self.text, start, end, self.separator);
                    let len = end - start - usize::from(cr);
                    let line = &self.text[start..start + len];
                    if let Some(score) = term.anchored_score(line) {
                        out.push(Hit::new(start, len, cr, score));
                    }
                }
                next
            }
        }
    }

    fn scan_lines(
        &self,
        term: &Term,
        from: usize,
        to: usize,
        task: &Task,
        out: &mut Vec<Hit>,
    ) -> usize {
        let text = self.text;
        let separator = Key::exact(self.separator);
        let prefix = term.kind == Kind::Prefix;
        let edge = if prefix {
            term.needle.keys[0]
        } else {
            term.needle.keys[term.needle.len() - 1]
        };
        let mut each = |start: usize, end: usize| {
            let cr = end < to && has_cr(text, start, end, self.separator);
            let len = end - start - usize::from(cr);
            if let Some(score) = self.edge_score(term, start, start + len, task.scored) {
                out.push(Hit::new(start, len, cr, score));
            }
            task.max > 0 && out.len() >= task.max
        };
        // The line that holds the next block starts here.
        let mut start = from;
        let mut at = from;
        while at + 64 <= to {
            let m = Wide::at(text, at);
            let ends = m.of(separator);
            // White space to leave out, and characters that fold, can stand next to the edge.
            let near = m.of(edge) | m.range(0, b' ') | m.range(0x7f, 0xff);
            let mut set = if prefix {
                // First bytes of lines.
                (ends << 1 | u64::from(start == at)) & !ends & near
            } else {
                // Ends of lines after a last byte. That of the first line can be a block before.
                ends & (near << 1 | 1)
            };
            while set != 0 {
                let bit = set.trailing_zeros() as usize;
                set &= set - 1;
                let (from, end) = if prefix {
                    let rest = ends >> bit;
                    let end = if rest != 0 {
                        at + bit + rest.trailing_zeros() as usize
                    } else {
                        find(text, at + 64, to, separator).unwrap_or(to)
                    };
                    (at + bit, end)
                } else {
                    let before = ends & u64::before(bit);
                    let from = if before != 0 {
                        at + before.highest() + 1
                    } else {
                        start
                    };
                    (from, at + bit)
                };
                if end > from && each(from, end) {
                    return to.min(end + 1);
                }
            }
            if ends != 0 {
                start = at + ends.highest() + 1;
            }
            at += 64;
        }
        if prefix && start < at {
            // The line was looked at when it started.
            start = find(text, at, to, separator).map_or(to, |end| end + 1);
        }
        while start < to {
            let end = find(text, start.max(at), to, separator).unwrap_or(to);
            if each(start, end) {
                return to.min(end + 1);
            }
            start = to.min(end + 1);
        }
        to
    }

    /// The score of a term at the start or the end of a line.
    #[inline(always)]
    fn edge_score(&self, term: &Term, start: usize, end: usize, scored: bool) -> Option<i64> {
        let line = &self.text[start..end];
        let needle = &term.needle;
        let n = needle.len();
        let (from, to) = term.window(line);
        if to - from < n {
            return None;
        }
        let at = if term.kind == Kind::Prefix {
            from
        } else {
            to - n
        };
        match same_at(needle, line, at) {
            Some(case) => {
                let place = bonus(&line[from..to], at - from);
                Some(if scored {
                    32 + run(n) + place - case
                } else {
                    0
                })
            }
            None if needle.folds_wide && !line[at..at + n].is_ascii() => {
                let score = term.anchored_score(line)?;
                Some(if scored { score } else { 0 })
            }
            None => None,
        }
    }

    fn scan_substring(
        &self,
        needle: &Needle,
        from: usize,
        to: usize,
        task: &Task,
        out: &mut Vec<Hit>,
    ) -> usize {
        let text = self.text;
        let separator = Key::exact(self.separator);
        let n = needle.len();
        let last = n - 1;
        // The start of the line that is searched, or of one behind it.
        let mut floor = from;
        let mut at = from;
        while at + last < to {
            let mut set = 0;
            let block = at + last + 64 <= to;
            if block {
                set = Wide::at(text, at).of(needle.keys[0]);
                if set != 0 && last > 0 {
                    set &= Wide::at(text, at + last).of(needle.keys[last]);
                }
            } else {
                for i in at..to - last {
                    if needle.keys[0].hits(text[i]) && needle.keys[last].hits(text[i + last]) {
                        set |= 1 << (i - at);
                    }
                }
            }
            let mut next = if block { at + 64 } else { to };
            while set != 0 {
                let here = at + set.trailing_zeros() as usize;
                set &= set - 1;
                if here < floor {
                    continue;
                }
                let Some(case) = same_at(needle, text, here) else {
                    continue;
                };
                let start = line_start(text, floor, here, self.separator);
                let end = find(text, here + n, to, separator).unwrap_or(to);
                floor = to.min(end + 1);
                let cr = end < to && has_cr(text, start, end, self.separator);
                let len = end - start - usize::from(cr);
                let score = if task.scored {
                    32 + run(n) + bonus(&text[start..start + len], here - start) - case
                } else {
                    0
                };
                out.push(Hit::new(start, len, cr, score));
                if task.max > 0 && out.len() >= task.max {
                    return floor;
                }
                if floor > next {
                    next = floor;
                    break;
                }
            }
            at = next;
        }
        to
    }

    /// The matching lines, or the best ones up to `limit`, in any order.
    pub fn collect(&self, limit: Option<usize>, threads: usize) -> Vec<Hit> {
        let size = self.text.len();
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let threads = threads.min(cores);
        let many = || memchr::memchr_iter(self.separator, self.text).count() >= PARALLEL_LINES;
        if threads < 2 || size < PARALLEL_BYTES || !many() {
            return self.collect_part(0, size, limit);
        }
        self.collect_parts(limit, threads)
    }

    pub fn collect_parts(&self, limit: Option<usize>, threads: usize) -> Vec<Hit> {
        let size = self.text.len();
        let mut parts = Vec::with_capacity(threads);
        let mut start = 0;
        for i in 1..threads {
            let target = size / threads * i;
            if target < start {
                continue;
            }
            let Some(n) = memchr::memchr(self.separator, &self.text[target..]) else {
                break;
            };
            parts.push((start, target + n + 1));
            start = target + n + 1;
        }
        parts.push((start, size));
        let runs: Vec<Vec<Hit>> = std::thread::scope(|s| {
            let work = |(from, to)| move || self.collect_part(from, to, limit);
            let rest: Vec<_> = parts[1..].iter().map(|p| s.spawn(work(*p))).collect();
            let first = work(parts[0])();
            let rest = rest.into_iter().map(|t| t.join().expect("no panics"));
            std::iter::once(first).chain(rest).collect()
        });
        let count = runs.iter().map(Vec::len).sum();
        match limit {
            Some(n) if count > n => {
                let mut kept = Kept::new(limit, 0);
                runs.into_iter().flatten().for_each(|hit| kept.push(hit));
                kept.finish()
            }
            _ => {
                let mut hits = Vec::with_capacity(count);
                runs.iter().for_each(|run| hits.extend_from_slice(run));
                hits
            }
        }
    }

    pub fn collect_part(&self, from: usize, to: usize, limit: Option<usize>) -> Vec<Hit> {
        let mut m = Matcher::new();
        let mut kept = Kept::new(limit, to - from);
        let mut next = from;
        let mut batch = Vec::with_capacity(BATCH);
        while next < to {
            if let Kept::All(hits) = &mut kept {
                // Without a limit the hits need no second place.
                let max = if self.plan.lead == Lead::Only {
                    0
                } else {
                    usize::MAX
                };
                next = self.batch(&mut m, next, to, true, max, hits);
                continue;
            }
            batch.clear();
            next = self.batch(&mut m, next, to, true, BATCH, &mut batch);
            batch.iter().for_each(|hit| kept.push(*hit));
        }
        kept.finish()
    }
}

/// The score of a run of `n` bytes in the same case.
fn run(n: usize) -> i64 {
    28 * n as i64 - 12
}

/// How many bytes at `at` have the other case, when they are the needle.
#[inline(always)]
fn same_at(needle: &Needle, text: &[u8], at: usize) -> Option<i64> {
    let mut case = 0;
    let here = &text[at..at + needle.len()];
    for ((b, k), raw) in here.iter().zip(&needle.keys).zip(needle.text()) {
        if !k.hits(*b) {
            return None;
        }
        case += i64::from(b != raw);
    }
    Some(case)
}

/// Whether an ASCII term matches a loaded line.
#[inline(always)]
fn has(term: &Term, line: &[u8], part: Part) -> bool {
    let keys = &term.needle.keys;
    if keys.len() > line.len() {
        return false;
    }
    if term.kind == Kind::Fuzzy {
        return term.needle.sets_in_plain(part);
    }
    let last = keys.len() - 1;
    let mut set = part.of(keys[0]);
    if set != 0 && last > 0 {
        set &= part.of(keys[last]) >> last;
    }
    while set != 0 {
        if same_at(&term.needle, line, set.trailing_zeros() as usize).is_some() {
            return true;
        }
        set &= set - 1;
    }
    false
}

/// Sorts the best first. Many hits with few different scores and lengths are only counted.
/// `in_order` says that they come in the order of the input.
pub fn sort(hits: &mut Vec<Hit>, in_order: bool) {
    match in_order.then(|| ranked(hits)).flatten() {
        Some(sorted) => *hits = sorted,
        None => hits.sort_unstable_by(order),
    }
}

/// The hits in order, when one pass over a small table of scores and lengths can tell it. They
/// have to come in the order of the input.
pub fn ranked(hits: &[Hit]) -> Option<Vec<Hit>> {
    let n = hits.len();
    let high = hits.iter().map(|h| h.score).max()?;
    let low = hits.iter().map(|h| h.score).min()?;
    let longest = hits.iter().map(Hit::len).max()?;
    if n < 256 || low < -65_536 || high > 65_536 || longest > 1024 {
        return None;
    }
    let stride = longest + 1;
    let size = (high - low + 1) as usize * stride;
    if size > 131_072 || size > n * 8 || u32::try_from(n).is_err() {
        return None;
    }
    let slot = |h: &Hit| (high - h.score) as usize * stride + h.len();
    let mut slots = vec![0u32; size];
    for h in hits {
        slots[slot(h)] += 1;
    }
    let mut next = 0;
    for s in &mut slots {
        next += std::mem::replace(s, next);
    }
    let mut out = vec![Hit::new(0, 0, false, 0); n];
    for h in hits {
        let s = &mut slots[slot(h)];
        out[*s as usize] = *h;
        *s += 1;
    }
    Some(out)
}
