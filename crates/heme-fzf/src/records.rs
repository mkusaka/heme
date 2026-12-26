//! Splitting the input into candidates and finding the ones that match.
use crate::fuzzy::Matcher;
use crate::query::Query;
use std::cmp::Reverse;

/// Inputs above this size are searched by several threads.
const PARALLEL: usize = 1 << 20;

#[derive(Clone, Copy)]
pub struct Hit {
    pub score: i64,
    pub start: usize,
    /// Without a carriage return before the newline.
    pub end: usize,
}

impl Hit {
    /// Best first: the score, then the shorter line, then the earlier one.
    fn rank(&self) -> (Reverse<i64>, usize, usize) {
        (Reverse(self.score), self.end - self.start, self.start)
    }
}

/// A byte that every matching line holds, in either of two forms.
type Probe = Option<(u8, u8)>;

pub struct Search<'a> {
    text: &'a [u8],
    query: &'a Query,
    separator: u8,
    probe: Probe,
    scored: bool,
}

impl<'a> Search<'a> {
    pub fn new(text: &'a [u8], query: &'a Query, separator: u8, scored: bool) -> Search<'a> {
        Search {
            text,
            query,
            separator,
            probe: probe(text, query, separator),
            scored,
        }
    }

    /// The end of the candidate that starts at `start`, which goes on at least to `from`, and the
    /// start of the next one.
    fn line_at(&self, start: usize, from: usize) -> (usize, usize) {
        let text = self.text;
        match memchr::memchr(self.separator, &text[from..]) {
            Some(n) => {
                let at = from + n;
                let cr = self.separator == b'\n' && at > start && text[at - 1] == b'\r';
                (at - usize::from(cr), at + 1)
            }
            None => (text.len(), text.len()),
        }
    }

    /// Calls `each` for the matching candidates that start in `from..to`, until it returns false.
    pub fn run(&self, mut from: usize, to: usize, mut each: impl FnMut(Hit) -> bool) {
        let mut m = Matcher::default();
        while from < to {
            let mut start = from;
            let mut seen = from;
            if let Some((a, b)) = self.probe {
                let Some(n) = memchr::memchr2(a, b, &self.text[from..to]) else {
                    return;
                };
                seen = from + n;
                let before = memchr::memrchr(self.separator, &self.text[from..seen]);
                start = before.map_or(from, |n| from + n + 1);
            }
            let (end, next) = self.line_at(start, seen);
            from = next;
            let line = &self.text[start..end];
            let score = if self.scored {
                self.query.score(&mut m, line)
            } else {
                self.query.is_in(line).then_some(0)
            };
            if let Some(score) = score
                && !each(Hit { score, start, end })
            {
                return;
            }
        }
    }

    /// The `limit` best matches in order.
    pub fn best(&self, limit: usize, threads: usize) -> Vec<Hit> {
        let collect = |from, to| {
            let mut hits = Vec::new();
            self.run(from, to, |hit| {
                hits.push(hit);
                if hits.len() >= limit.saturating_mul(2).max(4096) {
                    // Everything behind the best `limit` can go.
                    hits.select_nth_unstable_by_key(limit - 1, Hit::rank);
                    hits.truncate(limit);
                }
                true
            });
            hits.sort_unstable_by_key(Hit::rank);
            hits.truncate(limit);
            hits
        };
        let size = self.text.len();
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let threads = threads.min(cores);
        if size < PARALLEL || threads < 2 {
            return collect(0, size);
        }
        let mut cuts = vec![0];
        for i in 1..threads {
            let at = (size / threads * i).max(cuts[cuts.len() - 1]);
            cuts.push(self.line_at(at, at).1);
        }
        cuts.push(size);
        let collect = &collect;
        let mut hits = std::thread::scope(|s| {
            let parts = cuts.windows(2).map(|w| (w[0], w[1]));
            let runs: Vec<_> = parts.map(|(a, b)| s.spawn(move || collect(a, b))).collect();
            let runs = runs.into_iter().map(|r| r.join().expect("no panics"));
            runs.collect::<Vec<_>>().concat()
        });
        // Stable sorting merges the sorted runs.
        hits.sort_by_key(Hit::rank);
        hits.truncate(limit);
        hits
    }
}

/// How often a byte is expected in the input. Lower is rarer.
fn frequency(b: u8, folded: bool) -> u8 {
    let letter = folded && b.is_ascii_alphabetic();
    let base = match b {
        0x80.. => 2,
        b'A'..=b'Z' if !letter => 4,
        _ => match b.to_ascii_lowercase() {
            b'q' | b'z' | b'x' | b'j' => 6,
            b'k' | b'v' | b'w' | b'y' => 12,
            b'f' | b'b' | b'g' | b'h' => 18,
            b'm' | b'p' | b'd' | b'u' => 24,
            b'c' | b'l' => 30,
            b'0'..=b'9' => 36,
            b'a'..=b'z' => 40,
            b'/' | b'_' | b'.' | b'-' | b' ' => 60,
            _ => 8,
        },
    };
    if letter { base + 5 } else { base }
}

/// The rarest byte that has to be in every match.
fn probe(text: &[u8], query: &Query, separator: u8) -> Probe {
    let only = query.groups.iter().filter(|g| g.len() == 1).map(|g| &g[0]);
    let mut wide = None;
    let mut best = (u8::MAX, None);
    for term in only.filter(|t| !t.negate) {
        for &b in term.text.as_bytes() {
            // Folding can change other bytes, and the separator is in no candidate.
            if b == separator || b == b'\r' || (term.folded && !b.is_ascii()) {
                continue;
            }
            let rank = frequency(b, term.folded);
            if rank >= best.0 {
                continue;
            }
            if term.folded && matches!(b | 0x20, b's' | b'k') {
                // `ſ` and `K` match these too.
                let has = |s: &str| memchr::memmem::find(text, s.as_bytes()).is_some();
                if *wide.get_or_insert_with(|| has("ſ") || has("\u{212a}")) {
                    continue;
                }
            }
            let pair = if term.folded {
                (b.to_ascii_lowercase(), b.to_ascii_uppercase())
            } else {
                (b, b)
            };
            best = (rank, Some(pair));
        }
    }
    best.1
}
