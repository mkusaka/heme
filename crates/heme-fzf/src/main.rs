//! `hfzf`: filters lines by a fuzzy query, best match first.
#![cfg_attr(not(test), no_main)]

mod fuzzy;
mod options;
mod output;
mod plan;
mod query;
mod records;
mod simd;
mod sys;
mod tables;
#[cfg(test)]
mod tests;
mod units;

use fuzzy::Matcher;
use options::{Exit, Options};
use output::Output;
use plan::Plan;
use query::Query;
use records::{BATCH, Search};
use std::ffi::{c_char, c_int};
use std::os::fd::AsRawFd;

#[cfg_attr(not(test), unsafe(no_mangle))]
extern "C" fn main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: these are the arguments the C runtime passed to `main`.
    exec(&unsafe { sys::init(argc, argv) })
}

/// Runs the program and returns its exit code.
fn exec(args: &[Vec<u8>]) -> c_int {
    let result = match options::parse(args) {
        Ok(o) => run(&o),
        Err(Exit::Info(text)) => print(text.as_bytes()).map(|()| 0),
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
pub fn print(bytes: &[u8]) -> Result<(), String> {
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
    filter(o, &text).map(|any| if any { 0 } else { 1 })
}

/// Prints the matching lines, and says whether there are any.
fn filter(o: &Options, text: &[u8]) -> Result<bool, String> {
    let separator = if o.read0 { 0 } else { b'\n' };
    let plan = Plan::new(Query::parse(&o.query, o.exact, o.case), separator, text);
    if plan.impossible {
        return Ok(false);
    }
    let limit = o.limit.map(|n| usize::try_from(n).unwrap_or(usize::MAX));
    let mut out = Output::new(o, text, separator, &plan.query);
    if plan.query.groups.is_empty() {
        // Without terms every line matches, in the order of the input.
        out.everything(limit)?;
        return Ok(!text.is_empty());
    }
    let search = Search {
        text,
        plan: &plan,
        separator,
    };
    let mut any = false;
    if o.sort && limit != Some(0) {
        let mut hits = search.collect(limit, o.threads);
        any = !hits.is_empty();
        records::sort(&mut hits, limit.is_none());
        out.lines(&hits)?;
    } else {
        let scored = o.score && limit != Some(0);
        let mut m = Matcher::new();
        let mut left = limit.unwrap_or(usize::MAX);
        let mut hits = Vec::new();
        let mut next = 0;
        while next < text.len() && !(any && left == 0) {
            hits.clear();
            let max = left.clamp(1, BATCH);
            next = search.batch(&mut m, next, text.len(), scored, max, &mut hits);
            any |= !hits.is_empty();
            hits.truncate(left);
            left -= hits.len();
            out.lines(&hits)?;
        }
    }
    out.flush()?;
    Ok(any)
}
