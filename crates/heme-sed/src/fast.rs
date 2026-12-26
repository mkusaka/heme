//! Whole-buffer plans for common one-command scripts. They must print exactly what the VM prints.
use crate::err::Res;
use crate::io::{Output, Reader};
use crate::regex::Regex;
use crate::script::{Addr, Instr, Op, Part, Range, Script};
use crate::subst;
use crate::vm::{Mode, Outcome};
use memchr::{memchr, memchr_iter, memrchr};

pub enum Plan {
    /// No command, `p`, or `-n p`: how many times each line is printed.
    Copy(usize),
    Translit,
    /// Consecutive unaddressed `s` commands.
    Subst,
    /// `/re/d`, `/re/!d`, `-n /re/p`, `-n /re/!p`: keep the lines whose match equals the flag.
    Filter {
        re: usize,
        keep: bool,
    },
    /// Print (or drop) an inclusive range of line numbers.
    Lines {
        from: u64,
        to: u64,
        keep: bool,
    },
}

pub fn plan(s: &Script, mode: Mode, files: usize) -> Option<Plan> {
    if mode.unbuffered || !s.write_files.is_empty() {
        return None;
    }
    let quiet = mode.quiet;
    let [first, rest @ ..] = &s.instrs[..] else {
        return (!quiet).then_some(Plan::Copy(1));
    };
    if rest.is_empty() {
        let keep_matching = match first.op {
            Op::Print if quiet => Some(true),
            Op::Delete if !quiet => Some(false),
            _ => None,
        };
        match (first.addr.range, keep_matching) {
            (Range::Any, _) if first.addr.negated => return None,
            (Range::Any, _) if matches!(first.op, Op::Print) => {
                return Some(Plan::Copy(if quiet { 1 } else { 2 }));
            }
            (Range::Any, _) if matches!(first.op, Op::Translit(_)) && !quiet => {
                return Some(Plan::Translit);
            }
            (Range::One(Addr::Regex(Some(re))), Some(k)) => {
                let keep = k != first.addr.negated;
                return s.regexes[re]
                    .has_block_form()
                    .then_some(Plan::Filter { re, keep });
            }
            (range, Some(k)) if files <= 1 || mode.separate => {
                let (from, to) = match range {
                    Range::One(Addr::Line(n)) => (n, n),
                    Range::Two(Addr::Line(a), Addr::Line(b), _) if a > 0 => (a, b.max(a)),
                    Range::Two(Addr::Line(a), Addr::Plus(n), _) if a > 0 => {
                        (a, a.saturating_add(n))
                    }
                    _ => return None,
                };
                let keep = k != first.addr.negated;
                return Some(Plan::Lines { from, to, keep });
            }
            _ => {}
        }
    }
    // A separator produced by one command would split the line for the commands after it.
    let splits = |p: &Part| matches!(p, Part::Literal(l) if l.contains(&mode.sep));
    let simple = |(k, i): (usize, &Instr)| match i.op {
        Op::Subst(x) if i.addr.is_any() => {
            let sub = &s.substs[x];
            let last = k + 1 == s.instrs.len();
            (last || !sub.parts.iter().any(splits))
                && sub.re.is_some_and(|r| {
                    s.regexes[r].has_block_form()
                        || s.regexes[r].is_anchor_start()
                        || s.regexes[r].is_anchor_end()
                })
                && !sub.print
        }
        _ => false,
    };
    (!quiet && s.instrs.iter().enumerate().all(simple)).then_some(Plan::Subst)
}

struct Printer<'a> {
    out: &'a mut Output,
    sep: u8,
    owed: bool,
}

impl Printer<'_> {
    /// Prints whole lines; only the last one may lack its separator.
    fn lines(&mut self, data: &[u8]) {
        let Some(last) = data.last() else { return };
        self.settle();
        self.out.buf.extend_from_slice(data);
        self.owed = *last != self.sep;
    }

    fn settle(&mut self) {
        if self.owed {
            self.out.buf.push(self.sep);
            self.owed = false;
        }
    }
}

/// The line around `at`, including its separator.
fn line_at(data: &[u8], at: usize, sep: u8) -> (usize, usize) {
    let start = memrchr(sep, &data[..at]).map_or(0, |p| p + 1);
    let end = memchr(sep, &data[at..]).map_or(data.len(), |p| at + p + 1);
    (start, end)
}

fn strip(line: &[u8], sep: u8) -> (&[u8], bool) {
    match line.split_last() {
        Some((l, body)) if *l == sep => (body, true),
        _ => (line, false),
    }
}

/// The next line holding a match at or after `from` (a line start). `re` is a block form.
fn next_hit(re: &mut Regex, data: &[u8], from: usize, sep: u8) -> Res<Option<(usize, usize)>> {
    if from >= data.len() {
        return Ok(None);
    }
    Ok(match re.find_at(data, from)? {
        // An empty hit past the final separator is on no line at all.
        Some(hit) if hit.lo < data.len() || data.last() != Some(&sep) => {
            Some(line_at(data, hit.lo, sep))
        }
        _ => None,
    })
}

fn substitute(s: &mut Script, i: usize, data: &[u8], sep: u8, out: &mut Vec<u8>) -> Res<()> {
    let sub = &s.substs[i];
    let re = &mut s.regexes[sub.re.unwrap()];
    let scan = re.has_block_form();
    if scan && sub.global && sub.nth <= 1 && !re.can_be_empty {
        return subst::apply_block(sub, re.block_form()?, data, out);
    }
    let mut at = 0;
    while at < data.len() {
        let (start, end) = if scan {
            match next_hit(re.block_form()?, data, at, sep)? {
                Some(x) => x,
                None => break,
            }
        } else {
            (at, line_at(data, at, sep).1)
        };
        out.extend_from_slice(&data[at..start]);
        let (body, terminated) = strip(&data[start..end], sep);
        if subst::apply(sub, re, body, out)? {
            if terminated {
                out.push(sep);
            }
        } else {
            out.extend_from_slice(&data[start..end]);
        }
        at = end;
    }
    out.extend_from_slice(&data[at..]);
    Ok(())
}

/// Offset just past the `n`-th separator, or `None` when there are fewer.
fn skip_lines(data: &[u8], n: u64, sep: u8) -> Option<usize> {
    match usize::try_from(n) {
        Ok(0) => Some(0),
        Ok(n) => memchr_iter(sep, data).nth(n - 1).map(|p| p + 1),
        Err(_) => None,
    }
}

pub fn run(
    s: &mut Script,
    plan: &Plan,
    mode: Mode,
    mut reader: Reader,
    out: &mut Output,
) -> Res<Outcome> {
    let sep = mode.sep;
    reader.anonymous = true;
    let mut p = Printer {
        out,
        sep,
        owed: false,
    };
    let (mut line, mut current) = (0u64, usize::MAX);
    let (mut a, mut b) = (vec![], vec![]);
    while let Some((data, file)) = reader.read_block()? {
        if mode.separate && file != current {
            line = 0;
        }
        current = file;
        match *plan {
            Plan::Copy(1) => p.lines(data),
            Plan::Copy(_) => {
                for l in data.split_inclusive(|b| *b == sep) {
                    p.lines(l);
                    p.lines(l);
                }
            }
            Plan::Translit => {
                let mut lut = s.luts[0];
                lut[usize::from(sep)] = sep;
                // `y` may produce a separator, so the last byte cannot tell whether one is owed.
                let terminated = data.last() == Some(&sep);
                for b in data.iter_mut() {
                    *b = lut[usize::from(*b)];
                }
                p.lines(data);
                p.owed = !terminated;
            }
            Plan::Subst => {
                // As with `y`, a replacement can end in a separator of its own.
                let terminated = data.last() == Some(&sep);
                p.settle();
                a.clear();
                let n = s.instrs.len();
                for k in 0..n {
                    let Op::Subst(i) = s.instrs[k].op else {
                        unreachable!("the plan only accepts s commands")
                    };
                    let input = if k == 0 { &*data } else { &a[..] };
                    if k + 1 == n {
                        substitute(s, i, input, sep, &mut p.out.buf)?;
                    } else {
                        b.clear();
                        substitute(s, i, input, sep, &mut b)?;
                        std::mem::swap(&mut a, &mut b);
                    }
                }
                p.owed = !terminated;
            }
            Plan::Filter { re, keep } => {
                let re = s.regexes[re].block_form()?;
                let mut at = 0;
                while let Some((start, end)) = next_hit(re, data, at, sep)? {
                    if keep {
                        p.lines(&data[start..end]);
                    } else {
                        p.lines(&data[at..start]);
                    }
                    at = end;
                }
                if !keep {
                    p.lines(&data[at..]);
                }
            }
            Plan::Lines { from, to, keep } => {
                let n = data.len();
                let lo = if line + 1 >= from {
                    0
                } else {
                    skip_lines(data, from - 1 - line, sep).unwrap_or(n)
                };
                let hi = if line >= to {
                    0
                } else {
                    skip_lines(data, to - line, sep).unwrap_or(n)
                };
                let lo = lo.min(hi);
                if keep {
                    p.lines(&data[lo..hi]);
                } else {
                    p.lines(&data[..lo]);
                    p.lines(&data[hi..]);
                }
                if line < to {
                    line += memchr_iter(sep, data).count() as u64;
                }
            }
        }
        p.out.flush_if_full()?;
        if p.out.closed {
            break;
        }
    }
    p.out.flush()?;
    let failed = reader.failed;
    Ok(Outcome {
        code: if failed && !p.out.closed { 2 } else { 0 },
        quit: false,
        failed,
    })
}
