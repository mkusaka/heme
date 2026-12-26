//! Finding the matching lines of a text for one fuzzy ASCII term. Loads 64 bytes at once, which
//! are often enough for the line, for its end and for the needle.
use super::masks::{Bits, Key, Masks, Part, Wide, find};
use super::{Hit, Matcher, Needle, pair};

/// A byte that every matching line has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Skip {
    pub key: Key,
    /// It is the first byte of the needle.
    pub first: bool,
}

/// What a scan looks for, and how it reads the text.
#[derive(Clone, Copy)]
pub struct Task {
    pub separator: u8,
    /// Without it every hit has the score 0.
    pub scored: bool,
    pub skip: Option<Skip>,
    /// No line can match by a character that is not ASCII.
    pub plain: bool,
    /// Stop after this many hits. 0 for no limit.
    pub max: usize,
}

/// The start of the line that holds `at`, not before `floor`.
#[inline(always)]
pub fn line_start(text: &[u8], floor: usize, at: usize, separator: u8) -> usize {
    let mut end = at;
    while end >= floor + 64 {
        let set = Wide::at(text, end - 64).of(Key::exact(separator));
        if set != 0 {
            return end - 64 + set.highest() + 1;
        }
        end -= 64;
    }
    if let Some(base) = end.checked_sub(64) {
        let set = Wide::at(text, base).of(Key::exact(separator));
        return if set == 0 {
            floor
        } else {
            floor.max(base + set.highest() + 1)
        };
    }
    while end > floor && text[end - 1] != separator {
        end -= 1;
    }
    end
}

/// Whether a carriage return before `end` belongs to the end of the line.
#[inline(always)]
pub fn has_cr(text: &[u8], start: usize, end: usize, separator: u8) -> bool {
    separator == b'\n' && end > start && end < text.len() && text[end - 1] == b'\r'
}

impl Matcher {
    /// Adds the matching lines of `text[from..to]` to `out`. Returns where the next scan goes on.
    pub fn scan(
        &mut self,
        needle: &Needle,
        text: &[u8],
        from: usize,
        to: usize,
        task: &Task,
        out: &mut Vec<Hit>,
    ) -> usize {
        if needle.len() == 0 {
            return to;
        }
        // Skipping to the end of a line would join it with the next one.
        let skip = task.skip.filter(|s| !s.key.hits(task.separator));
        let separator = Key::exact(task.separator);
        let wide = needle.folds_wide && !task.plain;
        let short = needle.len() <= 2;
        // The skip byte is in every line that gets here.
        let mut probe = needle.probes[0];
        if skip.is_some_and(|s| s.key == needle.keys[probe]) {
            probe = needle.probes[1];
        }
        let full = |out: &Vec<Hit>| task.max > 0 && out.len() >= task.max;
        let mut next = from;
        while next < to {
            let mut start = next;
            let mut seen = start;
            let mut first = None;
            if let Some(skip) = skip {
                let Some(at) = find(text, start, to, skip.key) else {
                    return to;
                };
                start = line_start(text, start, at, task.separator);
                seen = at + 1;
                first = skip.first.then_some(at - start);
            }
            if start + 64 <= text.len() {
                let m = Wide::at(text, start);
                let mut ends = m.of(separator);
                if to < start + 64 {
                    ends &= u64::before(to - start);
                }
                if ends != 0 && short && skip.is_none() {
                    next = start + ends.highest() + 1;
                    if self.scan_short(needle, text, start, &m, ends, wide, task, out) {
                        // The limit was reached before the last line.
                        let last = out[out.len() - 1];
                        return last.start + last.raw_len() + 1;
                    }
                    continue;
                }
                if ends != 0 || to <= start + 64 {
                    let end = if ends != 0 { start + ends.lowest() } else { to };
                    next = to.min(end + 1);
                    let cr = end < to && has_cr(text, start, end, task.separator);
                    let len = end - start - usize::from(cr);
                    if len < needle.len() {
                        continue;
                    }
                    let line = &text[start..start + len];
                    let part = m.within(u64::before(len));
                    let score = if task.scored {
                        self.score_probed(needle, line, part, probe, wide)
                    } else {
                        let found = needle.sets_in_probed(part, probe, wide);
                        let found = found.unwrap_or_else(|| needle.is_in_wide(line));
                        found.then_some(0)
                    };
                    if let Some(score) = score {
                        out.push(Hit::new(start, len, cr, score));
                        if full(out) {
                            return next;
                        }
                    } else if skip.is_none() && !(wide && m.non_ascii()) {
                        // Leave out the lines behind this one that miss the rarest byte too.
                        let rest = m.of(needle.keys[probe]) & u64::since(len);
                        let hopeless = if rest == 0 {
                            ends
                        } else {
                            ends & u64::before(rest.lowest())
                        };
                        if hopeless != 0 && part.of(needle.keys[probe]) == 0 {
                            next = next.max(start + hopeless.highest() + 1);
                        }
                    }
                    continue;
                }
                seen = seen.max(start + 64);
            }
            let end = find(text, seen.min(to), to, separator).unwrap_or(to);
            next = to.min(end + 1);
            let cr = end < to && has_cr(text, start, end, task.separator);
            let len = end - start - usize::from(cr);
            if len < needle.len() {
                continue;
            }
            let line = &text[start..start + len];
            let score = match first {
                Some(at) if task.scored => self.score_from(needle, line, at),
                _ => self.line_score(needle, line, task),
            };
            if let Some(score) = score {
                out.push(Hit::new(start, len, cr, score));
                if full(out) {
                    return next;
                }
            }
        }
        to
    }

    /// The score in a line of up to 64 bytes that is loaded already.
    #[inline(always)]
    pub fn score_loaded(&mut self, needle: &Needle, line: &[u8], m: Part) -> Option<i64> {
        if needle.len() > line.len() {
            return None;
        }
        self.score_probed(needle, line, m, needle.probes[0], needle.folds_wide)
    }

    fn line_score(&mut self, needle: &Needle, line: &[u8], task: &Task) -> Option<i64> {
        if task.scored {
            self.score(needle, line)
        } else {
            needle.is_in(line).then_some(0)
        }
    }

    /// All lines in 64 bytes at once, for one or two needle bytes. Whether the limit was reached.
    #[inline(always)]
    #[expect(clippy::too_many_arguments)]
    fn scan_short(
        &mut self,
        needle: &Needle,
        text: &[u8],
        base: usize,
        m: &Wide,
        mut ends: u64,
        wide: bool,
        task: &Task,
        out: &mut Vec<Hit>,
    ) -> bool {
        let n = needle.len();
        let first = m.of(needle.keys[0]);
        if first == 0 && !wide {
            return false;
        }
        let second = if n == 2 { m.of(needle.keys[1]) } else { 0 };
        let mut from = 0;
        while ends != 0 {
            let end = ends.lowest();
            ends = ends.without_lowest();
            let start = std::mem::replace(&mut from, end + 1);
            let cr = task.separator == b'\n' && end > start && text[base + end - 1] == b'\r';
            let len = end - start - usize::from(cr);
            if len < n {
                continue;
            }
            let line = &text[base + start..base + start + len];
            let valid = u64::before(start + len) & u64::since(start);
            let (a, b) = ((first & valid) >> start, (second & valid) >> start);
            let score = if wide && m.non_ascii_in(valid) {
                self.line_score(needle, line, task)
            } else if a == 0 || n == 2 && b & u64::since(a.lowest() + 1) == 0 {
                None
            } else if !task.scored {
                Some(0)
            } else if n == 1 {
                Some(pair::single(needle, line, a))
            } else {
                pair::pair(needle, line, a, b)
            };
            if let Some(score) = score {
                out.push(Hit::new(base + start, len, cr, score));
                if task.max > 0 && out.len() >= task.max {
                    return true;
                }
            }
        }
        false
    }
}

impl Needle {
    /// Whether a loaded line has the needle, starting with its rarest byte.
    #[inline(always)]
    fn sets_in_probed<M: Masks>(&self, m: M, probe: usize, wide: bool) -> Option<bool> {
        if m.of(self.keys[probe]) == M::Bits::NONE && !(wide && self.keys[probe].folds_wide()) {
            return Some(false);
        }
        if wide {
            self.sets_in(m)
        } else {
            Some(self.sets_in_plain(m))
        }
    }
}
