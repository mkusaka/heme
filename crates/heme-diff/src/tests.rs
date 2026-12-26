//! Blood's tests of `bdiff` and `pkg/diff`, one for one and under the same names. The "Test map" in
//! docs/tools/hdiff.md lists those without a counterpart.
mod bdiff;
mod compare;
mod diff;
mod differ;
mod patch;
mod tables;

use crate::compare::{Comparison, Rules, Stats};
use crate::files::{File, Pair, Source};
use crate::lines::split_starts;
use crate::options::{self, Fault, Options, Style};
use crate::render::{Out, render};
use crate::script::{Edit, Lines, Op};
use crate::sys::capture::{self, Streams};

const PLAIN: Rules = Rules {
    space: crate::compare::Space::Exact,
    ignore_case: false,
    ignore_blank: false,
    minimal: false,
};
const MINIMAL: Rules = Rules {
    minimal: true,
    ..PLAIN
};

/// Blood's `std.rand`, for fixtures that depend on its numbers.
struct Rng(u64);

fn splitmix(z: u64) -> u64 {
    let z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ z >> 31
}

const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GAMMA);
        splitmix(self.0)
    }

    fn below(&mut self, n: u64) -> u64 {
        let skip = (u64::MAX - n + 1) % n;
        loop {
            let x = self.next();
            if x >= skip {
                return x % n;
            }
        }
    }

    // What Blood's test tape offers.

    fn pick(&mut self, n: usize) -> usize {
        self.below(n as u64) as usize
    }

    fn span(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.pick(hi - lo + 1)
    }

    fn bool(&mut self) -> bool {
        self.pick(2) == 0
    }

    fn from<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.pick(items.len())]
    }

    /// Up to `max` lines out of `kinds` different ones. With `tricky`, some look like parts of a
    /// patch.
    fn document(&mut self, max: usize, kinds: usize, tricky: bool) -> Vec<u8> {
        let n = self.span(0, max);
        let mut out = String::new();
        for i in 0..n {
            if tricky && self.pick(5) == 0 {
                out += self.from(&tables::TRICKY_LINES);
            } else {
                out += &format!("L{}", self.pick(kinds));
            }
            if i + 1 == n && self.pick(3) == 0 {
                if self.pick(4) == 0 {
                    out.push('\r');
                }
            } else {
                out += if self.pick(4) == 1 { "\r\n" } else { "\n" };
            }
        }
        out.into_bytes()
    }
}

fn words(args: &[&str]) -> Vec<Vec<u8>> {
    args.iter().map(|a| a.as_bytes().to_vec()).collect()
}

fn parse(args: &[&str]) -> Options {
    match options::parse(&words(args)) {
        Ok(o) => o,
        Err(Fault::Bad(text)) => panic!("{args:?}: {text}"),
        Err(_) => panic!("{args:?}"),
    }
}

/// Runs a command line like `main`, and returns its exit code.
fn exec_raw(args: &[Vec<u8>]) -> i32 {
    // Both failures, on standard output and on an input, end with 2.
    crate::run(args).unwrap_or(2)
}

fn exec(args: &[&str]) -> i32 {
    exec_raw(&words(args))
}

fn take_output() -> Vec<u8> {
    capture::with(|s| std::mem::take(&mut s.out))
}

fn feed(text: &str) {
    capture::with(|s| {
        *s = Streams {
            input: text.into(),
            ..Streams::default()
        }
    });
}

/// Two files with fixed names and times, for output that does not depend on the disk.
fn fixed_pair() -> Pair {
    // Header times are local times; upstream's test clock is at the epoch in UTC.
    set_env("TZ", Some("UTC"));
    Pair {
        a: File::absent(b"a".to_vec(), Source::Disk),
        b: File::absent(b"b".to_vec(), Source::Disk),
        child: false,
    }
}

fn set_env(name: &str, value: Option<&str>) {
    // SAFETY: nextest gives every test a process of its own, and no test that gets here has
    // started a thread.
    unsafe {
        match value {
            Some(v) => std::env::set_var(name, v),
            None => std::env::remove_var(name),
        }
    }
}

fn is_diff_ordered(edits: &[Edit]) -> bool {
    edits
        .windows(2)
        .all(|w| w[0].op != w[1].op && (w[0].op, w[1].op) != (Op::Insert, Op::Delete))
}

/// Whether the edits cover both texts in order, and equal runs are equal.
fn is_script(a: &[u8], b: &[u8], edits: &[Edit]) -> bool {
    let (sa, sb) = (split_starts(a), split_starts(b));
    let (mut i, mut j) = (0, 0);
    let valid = edits.iter().all(|e| {
        let placed = e.a == i && e.b == j && e.a_len + e.b_len > 0;
        i += e.a_len;
        j += e.b_len;
        placed
            && match e.op {
                Op::Equal => e.a_len == e.b_len && a[sa[e.a]..sa[i]] == b[sb[e.b]..sb[j]],
                Op::Delete => e.b_len == 0,
                Op::Insert => e.a_len == 0,
            }
    });
    valid && is_diff_ordered(edits) && i + 1 == sa.len() && j + 1 == sb.len()
}

fn count(edits: &[Edit]) -> Stats {
    let sum = |op| {
        let of = edits.iter().filter(|e| e.op == op);
        of.map(|e| e.a_len.max(e.b_len)).sum()
    };
    Stats {
        added: sum(Op::Insert),
        deleted: sum(Op::Delete),
        equal: sum(Op::Equal),
    }
}

/// The length of the longest common subsequence of lines, by the quadratic table.
fn lcs_length(a: &[u8], b: &[u8]) -> usize {
    let (sa, sb) = (split_starts(a), split_starts(b));
    let mut row = vec![0; sb.len()];
    for x in sa.windows(2) {
        let mut previous = 0;
        for (j, y) in sb.windows(2).enumerate() {
            let above = row[j + 1];
            row[j + 1] = if a[x[0]..x[1]] == b[y[0]..y[1]] {
                previous + 1
            } else {
                above.max(row[j])
            };
            previous = above;
        }
    }
    row[sb.len() - 1]
}

fn unified_options(old: &[u8], new: &[u8], context: usize) -> Options {
    Options {
        style: Style::Unified,
        context,
        labels: vec![old.to_vec(), new.to_vec()],
        ..Options::default()
    }
}

/// What `-u` prints for two texts under these labels.
fn unified_raw(a: &[u8], b: &[u8], old: &[u8], new: &[u8], context: usize) -> Vec<u8> {
    let o = unified_options(old, new, context);
    let c = Comparison::new(a, b, PLAIN, context);
    if !c.changed() {
        return Vec::new();
    }
    take_output();
    let mut out = Out::new();
    fixed_pair().preamble(&mut out, &o);
    render(&mut out, &c, &o, 0).unwrap();
    // Large output has been written in parts.
    out.flush().unwrap();
    take_output()
}

fn unified(a: &[u8], b: &[u8], old: &str, new: &str, context: usize) -> Vec<u8> {
    unified_raw(a, b, old.as_bytes(), new.as_bytes(), context)
}

#[track_caller]
fn assert_text(got: &[u8], want: &str) {
    assert_eq!(String::from_utf8_lossy(got), want);
}

/// Checks the script and that its patch turns `a` into `b`. Returns the script.
#[track_caller]
fn round_trip(a: &[u8], b: &[u8], context: usize) -> Vec<Edit> {
    let c = Comparison::new(a, b, PLAIN, context);
    assert!(is_script(a, b, &c.edits), "{:?}", c.edits);
    let s = c.stats();
    assert_eq!(count(&c.edits), s);
    let p = unified(a, b, "a/file", "b/file", context);
    if a == b {
        assert!(p.is_empty());
    } else {
        assert!(
            crate::patch::apply(a, &p).as_deref() == Ok(b),
            "{}",
            p.escape_ascii()
        );
    }
    c.edits
}

/// `prefix` and a number on each line.
fn numbered(prefix: &str, from: usize, to: usize) -> String {
    (from..to).map(|i| format!("{prefix}{i}\n")).collect()
}

fn lines<'a>(data: &'a [u8], starts: &'a [usize]) -> Lines<'a> {
    Lines { data, starts }
}
