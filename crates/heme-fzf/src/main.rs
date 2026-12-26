//! `hfzf`: filters lines by a fuzzy query, best match first.
#![cfg_attr(not(test), no_main)]

mod cli;
mod fuzzy;
mod options;
mod query;
mod records;
mod sys;
mod tables;
mod units;

use cli::{Shell, Stop};
use fuzzy::Matcher;
use options::{Exit, Options};
use query::Query;
use records::{Hit, Search};
use std::ffi::{c_char, c_int};
use std::os::fd::AsRawFd;

const VERSION: &str = concat!("hfzf ", env!("CARGO_PKG_VERSION"), "\n");
/// Output is written in pieces of about this size.
const BUFFER: usize = 256 * 1024;

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: these are the arguments the C runtime passed to `main`.
    let args = unsafe { sys::init(argc, argv) };
    let result = match options::parse(&args) {
        Ok(o) => run(&o),
        Err(Exit::Info(stop)) => {
            let text = match stop {
                Stop::Help => include_str!("help.txt"),
                Stop::Version => VERSION,
                Stop::Completions(Shell::Bash) => include_str!("completions/hfzf.bash"),
                Stop::Completions(Shell::Zsh) => include_str!("completions/hfzf.zsh"),
                Stop::Completions(Shell::Fish) => include_str!("completions/hfzf.fish"),
            };
            print(text.as_bytes()).map(|()| 0)
        }
        Err(Exit::Usage) => Err("bad arguments; see hfzf --help".into()),
        Err(Exit::Bytes(text)) => Err(text),
    };
    match result {
        Ok(code) => code,
        // The reader went away, which is not an error.
        Err(text) if text.is_empty() => 0,
        Err(text) => {
            sys::warn(format!("hfzf: {text}\n").as_bytes());
            2
        }
    }
}

/// Writes to standard output. The error text is empty when nobody reads any more.
fn print(bytes: &[u8]) -> Result<(), String> {
    sys::write_all(sys::STDOUT, bytes).map_err(|e| match e {
        libc::EPIPE => String::new(),
        _ => format!("<stdout>: {}", sys::message(e)),
    })
}

/// `path` with bytes that are not UTF-8 written as `\xNN`.
fn shown(path: &[u8]) -> String {
    let mut out = String::with_capacity(path.len());
    for chunk in path.utf8_chunks() {
        out.push_str(chunk.valid());
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

fn load(file: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let opened = file.map(|f| sys::open(f, libc::O_RDONLY, 0)).transpose();
    let text = opened.and_then(|fd| {
        let fd = fd.as_ref().map_or(0, |fd| fd.as_raw_fd());
        let size = sys::fstat(fd).map_or(0, |st| st.st_size);
        sys::read_all(fd, usize::try_from(size).unwrap_or(0))
    });
    text.map_err(|e| {
        let name = file.map_or("<stdin>".into(), shown);
        format!("{name}: {}", sys::message(e))
    })
}

fn run(o: &Options) -> Result<c_int, String> {
    let text = load(o.file.as_deref())?;
    let query = Query::parse(&o.query, o.exact, o.case);
    let separator = if o.read0 { 0 } else { b'\n' };
    let sort = o.sort && !query.groups.is_empty();
    let search = Search::new(&text, &query, separator, sort || o.score);
    let limit = usize::try_from(o.limit.unwrap_or(u64::MAX)).unwrap_or(usize::MAX);
    let mut out = Output {
        o,
        text: &text,
        query: &query,
        matcher: Matcher::default(),
        found: Vec::new(),
        buffer: Vec::new(),
    };
    let mut any = false;
    if sort && limit > 0 {
        let hits = search.best(limit, o.threads);
        any = !hits.is_empty();
        for hit in hits {
            out.line(hit)?;
        }
    } else {
        let mut left = limit;
        let mut result = Ok(());
        search.run(0, text.len(), |hit| {
            any = true;
            if left > 0 {
                left -= 1;
                result = out.line(hit);
            }
            left > 0 && result.is_ok()
        });
        result?;
    }
    print(&out.buffer)?;
    Ok(if any { 0 } else { 1 })
}

struct Output<'a> {
    o: &'a Options,
    text: &'a [u8],
    query: &'a Query,
    matcher: Matcher,
    found: Vec<usize>,
    buffer: Vec<u8>,
}

impl Output<'_> {
    fn line(&mut self, hit: Hit) -> Result<(), String> {
        if self.o.score {
            self.buffer.extend(format!("{}\t", hit.score).bytes());
        }
        // The carriage return that did not take part in matching is printed all the same.
        let cr = !self.o.read0 && self.text[hit.end..].starts_with(b"\r\n");
        let line = &self.text[hit.start..hit.end + usize::from(cr)];
        if self.o.color && !self.query.groups.is_empty() {
            let matched = &self.text[hit.start..hit.end];
            self.query
                .highlight(&mut self.matcher, matched, &mut self.found);
            paint(&mut self.buffer, line, &self.found);
        } else {
            self.buffer.extend_from_slice(line);
        }
        self.buffer.push(if self.o.print0 { 0 } else { b'\n' });
        if self.buffer.len() >= BUFFER {
            print(&self.buffer)?;
            self.buffer.clear();
        }
        Ok(())
    }
}

/// Paints every scalar that holds one of the bytes at `found` green.
fn paint(out: &mut Vec<u8>, line: &[u8], found: &[usize]) {
    let mut found = found.iter().peekable();
    let mut on = false;
    let mut at = 0;
    while at < line.len() {
        let end = at + units::unit(line, at).1;
        let mut hit = false;
        while found.next_if(|p| **p < end).is_some() {
            hit = true;
        }
        if hit != on {
            out.extend_from_slice(if hit { b"\x1b[1;32m" } else { b"\x1b[0m" });
            on = hit;
        }
        out.extend_from_slice(&line[at..end]);
        at = end;
    }
    if on {
        out.extend_from_slice(b"\x1b[0m");
    }
}
