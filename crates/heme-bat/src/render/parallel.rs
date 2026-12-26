//! Rendering a large file on several threads.
//!
//! The file is cut into blocks at line ends, preferably where a new top-level item seems to
//! start. Every block is rendered as if no construct were open there. The consumer writes the
//! blocks in order and knows the real lexer state at each cut: when a guess was wrong, it
//! renders that block again. The output is therefore the same as from one thread.
use super::{Buf, Painter, Ranges, count_newlines};
use crate::lut::find_byte;
use crate::sink::{Sink, SinkErr};
use crate::types::*;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, SyncSender, channel, sync_channel};

const MIN_LEN: usize = 1 << 20;
const BLOCK: usize = 1 << 18;
/// How far past a block's size to look for a better place to cut.
const CUT_WINDOW: usize = 1 << 14;
const MAX_WORKERS: usize = 8;

fn workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(MAX_WORKERS))
}

pub fn pays_off(lang: Lang, data: &[u8]) -> bool {
    lang != Lang::Plaintext && data.len() >= MIN_LEN && workers() > 1
}

/// End of the block that starts at `from`.
fn cut(data: &[u8], from: usize) -> usize {
    let at = from + BLOCK;
    if at + CUT_WINDOW >= data.len() {
        return data.len();
    }
    let window = &data[at..at + CUT_WINDOW];
    // After an empty line, an unindented line most likely starts something new.
    let item = window
        .windows(3)
        .position(|w| w[0] == b'\n' && w[1] == b'\n' && !w[2].is_ascii_whitespace());
    match item {
        Some(i) => at + i + 2,
        None => (find_byte(data, at, data.len(), b'\n') + 1).min(data.len()),
    }
}

struct Block<'d> {
    data: &'d [u8],
    first_line: usize,
}

struct Job<'d> {
    block: Block<'d>,
    out: Buf,
    done: SyncSender<(Buf, LexState)>,
}

/// What the rows of every block share.
struct Shared<'a> {
    painter: &'a Painter<'a>,
    highlight: &'a [LineRange],
    trim_cr: bool,
}

impl Shared<'_> {
    fn render(&self, block: &Block, lex: &mut LexState, out: &mut Buf) {
        let data = block.data;
        let mut highlight = Ranges::new(self.highlight);
        let mut spans = Vec::new();
        let (mut pos, mut line_no) = (0, block.first_line);
        while pos < data.len() {
            let nl = find_byte(data, pos, data.len(), b'\n');
            let line = &data[pos..nl];
            let lex_src = line.strip_suffix(b"\r").unwrap_or(line);
            let n = if self.trim_cr {
                lex_src.len()
            } else {
                line.len()
            };
            let hl = !self.highlight.is_empty() && highlight.hit(line_no);
            let (row, state) = ((&data[pos..], n), (&mut *lex, &mut spans));
            let had_nl = nl < data.len();
            self.painter
                .lex_row(out, row, lex_src, state, line_no, had_nl, hl);
            line_no += 1;
            pos = nl + 1;
        }
    }
}

pub fn render(
    painter: &Painter,
    data: &[u8],
    highlight: &[LineRange],
    trim_cr: bool,
    sink: &mut Sink,
) -> Result<(), SinkErr> {
    let shared = Shared {
        painter,
        highlight,
        trim_cr,
    };
    let workers = workers();
    let (jobs, queue) = channel::<Job>();
    let queue: Mutex<Receiver<Job>> = Mutex::new(queue);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let next = queue.lock().unwrap().recv();
                    // The consumer hangs up when it is done or its reader went away.
                    let Ok(mut job) = next else { return };
                    let mut lex = lex_state_normal();
                    shared.render(&job.block, &mut lex, &mut job.out);
                    let _ = job.done.send((job.out, lex));
                }
            });
        }
        // Moved in, so that every way out of this scope ends the workers.
        let jobs = jobs;
        let mut waiting = VecDeque::new();
        let mut spare: Vec<Buf> = Vec::new();
        let mut state = lex_state_normal();
        let (mut pos, mut line_no) = (0, 1);
        let (mut blocks, mut misses) = (0, 0);
        loop {
            // A language whose state is rarely neutral gains nothing from guessing.
            let guess = misses < 4 || misses * 2 < blocks;
            while pos < data.len() && (waiting.is_empty() || guess && waiting.len() < workers * 2) {
                let end = cut(data, pos);
                let part = &data[pos..end];
                let make = |data| Block {
                    data,
                    first_line: line_no,
                };
                let result = guess.then(|| {
                    let (done, result) = sync_channel(1);
                    let job = Job {
                        block: make(part),
                        out: spare.pop().unwrap_or_else(|| Buf::new(BLOCK * 2)),
                        done,
                    };
                    jobs.send(job).expect("the queue outlives this scope");
                    result
                });
                waiting.push_back((make(part), result));
                line_no += count_newlines(part);
                pos = end;
            }
            let Some((block, result)) = waiting.pop_front() else {
                return Ok(());
            };
            blocks += 1;
            let guessed = result.map(|r| r.recv().expect("a worker always answers"));
            let mut out = match guessed {
                Some((out, end)) if state == lex_state_normal() => {
                    state = end;
                    out
                }
                other => {
                    misses += usize::from(other.is_some());
                    let mut out = other.map_or_else(|| Buf::new(BLOCK * 2), |o| o.0);
                    out.clear();
                    shared.render(&block, &mut state, &mut out);
                    out
                }
            };
            sink.write(out.as_slice())?;
            out.clear();
            spare.push(out);
        }
    })
}
