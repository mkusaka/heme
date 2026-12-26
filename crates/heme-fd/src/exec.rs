//! `-x` and `-X`: command templates, and running them over the results in order.
use crate::out::mapped;
use crate::sys::{self, complain};
use std::ffi::OsStr;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

/// One piece of a command word or a `--format` template.
#[derive(Debug, PartialEq)]
pub enum Token {
    Text(Vec<u8>),
    /// `{}`
    Path,
    /// `{/}`
    Base,
    /// `{//}`
    Parent,
    /// `{.}`
    Stem,
    /// `{/.}`
    BaseStem,
}

/// Splits a template into literal runs and placeholders. `{{` and `}}` are literal braces, and a
/// placeholder whose closing brace is doubled is literal text.
pub fn parse_template(raw: &[u8]) -> Vec<Token> {
    let (mut out, mut text, mut i) = (vec![], vec![], 0);
    while i < raw.len() {
        let rest = &raw[i..];
        if rest.starts_with(b"{{") || rest.starts_with(b"}}") {
            text.push(raw[i]);
            i += 2;
            continue;
        }
        let hit = [
            (&b"{//}"[..], Token::Parent),
            (b"{/.}", Token::BaseStem),
            (b"{/}", Token::Base),
            (b"{.}", Token::Stem),
            (b"{}", Token::Path),
        ]
        .into_iter()
        .find(|(s, _)| rest.starts_with(s));
        match hit {
            Some((s, _)) if rest.get(s.len()) == Some(&b'}') => {
                text.extend_from_slice(s);
                i += s.len() + 1;
            }
            Some((s, token)) => {
                if !text.is_empty() {
                    out.push(Token::Text(std::mem::take(&mut text)));
                }
                out.push(token);
                i += s.len();
            }
            None => {
                text.push(raw[i]);
                i += 1;
            }
        }
    }
    if !text.is_empty() {
        out.push(Token::Text(text));
    }
    out
}

fn base(p: &[u8]) -> &[u8] {
    &p[memchr::memrchr(b'/', p).map_or(0, |i| i + 1)..]
}

fn parent(p: &[u8]) -> &[u8] {
    match memchr::memrchr(b'/', p) {
        None => b".",
        Some(0) => &p[..1],
        Some(i) => &p[..i],
    }
}

/// `p` without its extension, as fd rebuilds it: parent and stem rejoined, `./` dropped.
fn push_stem(out: &mut Vec<u8>, p: &[u8], sep: Option<&[u8]>) {
    let (dir, leaf) = (parent(p), base(p));
    let stem = match memchr::memrchr(b'.', leaf) {
        Some(i) if i > 0 => &leaf[..i],
        _ => leaf,
    };
    let short = match dir {
        b"." => &b""[..],
        [b'.', b'/', rest @ ..] => rest,
        _ => dir,
    };
    if stem == b"." {
        return mapped(out, short, sep);
    }
    if dir != b"." {
        mapped(out, short, sep);
        if !dir.ends_with(b"/") {
            mapped(out, b"/", sep);
        }
    }
    mapped(out, stem, sep);
}

/// Expands `tokens` for `path`. `trim` ignores trailing separators when splitting the path.
pub fn expand(tokens: &[Token], path: &[u8], trim: bool, sep: Option<&[u8]>, out: &mut Vec<u8>) {
    let mut short = path;
    while trim && short.len() > 1 && short.ends_with(b"/") {
        short = &short[..short.len() - 1];
    }
    for t in tokens {
        match t {
            Token::Text(b) => out.extend_from_slice(b),
            Token::Path => mapped(out, path, sep),
            Token::Base => mapped(out, base(short), sep),
            Token::Parent => mapped(out, parent(short), sep),
            Token::Stem => push_stem(out, path, sep),
            Token::BaseStem => push_stem(out, base(short), sep),
        }
    }
}

/// One parsed `-x` or `-X` command.
#[derive(Debug)]
pub struct Exec {
    pub batch: bool,
    pub(crate) words: Vec<Vec<Token>>,
}

fn has_placeholder(word: &[Token]) -> bool {
    word.iter().any(|t| !matches!(t, Token::Text(_)))
}

pub(crate) const BATCH_BYTES: usize = 128_000;
pub(crate) const BATCH_RESULTS: usize = 4096;
/// Commands started per window, in multiples of the worker count.
const WINDOW_WAVES: usize = 8;

impl Exec {
    /// `None` is a command fd refuses: no words, or for `-X` a placeholder in the program or in
    /// more than one word.
    pub fn parse(words: &[Vec<u8>], batch: bool) -> Option<Exec> {
        let words: Vec<_> = words.iter().map(|w| parse_template(w)).collect();
        let marked = words.iter().filter(|w| has_placeholder(w)).count();
        let bad = batch && (marked > 1 || words.first().is_some_and(|w| has_placeholder(w)));
        (!words.is_empty() && !bad).then_some(Exec { batch, words })
    }

    /// The command line for `paths`, appending them when no word has a placeholder.
    pub(crate) fn argv(&self, paths: &[&[u8]]) -> Vec<Vec<u8>> {
        let mut out = vec![];
        for w in &self.words {
            let render = |p: &[u8]| {
                let mut v = vec![];
                expand(w, p, false, None, &mut v);
                v
            };
            if has_placeholder(w) {
                out.extend(paths.iter().map(|p| render(p)));
            } else {
                out.push(render(b""));
            }
        }
        if !self.words.iter().any(|w| has_placeholder(w)) {
            out.extend(paths.iter().map(|p| p.to_vec()));
        }
        out
    }

    /// Where the argument list that starts with `paths[start]` ends: before it would pass
    /// `budget` bytes, or at `limit` results. One path that is too long runs alone.
    pub(crate) fn batch_end(
        &self,
        paths: &[&[u8]],
        start: usize,
        budget: usize,
        limit: usize,
    ) -> usize {
        let literal = |t: &Token| if let Token::Text(b) = t { b.len() } else { 0 };
        let fixed = self.words.iter().flatten().map(literal).sum::<usize>() + self.words.len();
        let marked = self.words.iter().find(|w| has_placeholder(w));
        let mut rendered = vec![];
        let mut cost = |p: &[u8]| match marked {
            Some(w) => {
                rendered.clear();
                expand(w, p, false, None, &mut rendered);
                rendered.len() + 1
            }
            None => p.len() + 1,
        };
        let (mut end, mut bytes) = (start, fixed);
        while end < paths.len() && end - start < limit {
            let c = cost(paths[end]);
            if end > start && bytes + c > budget {
                break;
            }
            bytes += c;
            end += 1;
        }
        end
    }

    /// Splits results into argument lists the system accepts.
    fn batches(&self, paths: &[&[u8]], limit: usize) -> Vec<Vec<Vec<u8>>> {
        let limit = if limit == 0 { BATCH_RESULTS } else { limit };
        let (mut out, mut start) = (vec![], 0);
        while start < paths.len() {
            let end = self.batch_end(paths, start, BATCH_BYTES, limit);
            out.push(self.argv(&paths[start..end]));
            start = end;
        }
        out
    }
}

pub(crate) struct Finished {
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
    pub(crate) ok: bool,
}

fn set_nonblocking(fd: RawFd) {
    // SAFETY: `fcntl` on an open descriptor with integer arguments touches no memory.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
    }
}

/// Moves what is ready into `into`; `false` at end of file.
fn drain(from: &mut impl Read, into: &mut Vec<u8>) -> bool {
    let mut buf = [0; 16 * 1024];
    loop {
        match from.read(&mut buf) {
            Ok(0) => return false,
            Ok(n) => into.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return e.kind() == io::ErrorKind::WouldBlock,
        }
    }
}

/// Collects a child's output. A grandchild that keeps the pipes open does not delay the end:
/// once the child itself is gone, whatever has been written is all there is.
fn collect(mut child: Child) -> io::Result<Finished> {
    let mut out = child.stdout.take().expect("stdout is piped");
    let mut err = child.stderr.take().expect("stderr is piped");
    set_nonblocking(out.as_raw_fd());
    set_nonblocking(err.as_raw_fd());
    let (mut stdout, mut stderr) = (vec![], vec![]);
    let (mut out_open, mut err_open) = (true, true);
    let status = loop {
        let fds = [(out_open, out.as_raw_fd()), (err_open, err.as_raw_fd())];
        let mut polled = fds.map(|(open, fd)| libc::pollfd {
            fd: if open { fd } else { -1 },
            events: libc::POLLIN,
            revents: 0,
        });
        if out_open || err_open {
            // SAFETY: `polled` is a live array of two entries.
            unsafe { libc::poll(polled.as_mut_ptr(), 2, 20) };
        }
        let idle = polled.iter().all(|p| p.revents == 0);
        let done = if !(out_open || err_open) {
            Some(child.wait()?)
        } else if idle {
            child.try_wait()?
        } else {
            None
        };
        out_open = out_open && drain(&mut out, &mut stdout);
        err_open = err_open && drain(&mut err, &mut stderr);
        if let Some(status) = done {
            break status;
        }
    };
    Ok(Finished {
        stdout,
        stderr,
        ok: status.success(),
    })
}

pub(crate) type Outcome = Result<Finished, (Vec<u8>, io::Error)>;

fn run_one(argv: &[Vec<u8>], cwd: Option<&[u8]>) -> Outcome {
    let mut cmd = Command::new(OsStr::from_bytes(&argv[0]));
    cmd.args(argv[1..].iter().map(|a| OsStr::from_bytes(a)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(d) = cwd {
        cmd.current_dir(OsStr::from_bytes(d));
    }
    cmd.spawn()
        .and_then(collect)
        .map_err(|e| (argv[0].clone(), e))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The reader of standard output went away, which ends the run quietly.
    Closed,
    Failed,
}

/// Prints one finished command, its stdout before its stderr. `Ok` says whether it succeeded.
pub(crate) fn forward(o: Outcome) -> Result<bool, Stop> {
    match o {
        Err((program, e)) => {
            let program = match &String::from_utf8_lossy(&program)[..] {
                "" => "a command".to_string(),
                p => format!("'{p}'"),
            };
            complain!("could not run {program}: {}", sys::message(&e));
            Ok(false)
        }
        Ok(f) => {
            match sys::write_stdout(&f.stdout) {
                Ok(true) => {}
                Ok(false) => return Err(Stop::Closed),
                Err(_) => {
                    complain!("could not forward a command's output");
                    return Err(Stop::Failed);
                }
            }
            sys::write_stderr(&f.stderr);
            Ok(f.ok)
        }
    }
}

/// Runs each job, a sequence of command lines that stops at its first failure, across `width`
/// workers. Output is printed in job order, one whole job at a time.
fn run_jobs(jobs: &[Vec<Vec<Vec<u8>>>], width: usize, cwd: Option<&[u8]>) -> Result<bool, Stop> {
    let mut all_ok = true;
    for window in jobs.chunks(width.saturating_mul(WINDOW_WAVES)) {
        let next = AtomicUsize::new(0);
        let (tx, rx) = mpsc::channel::<(usize, Vec<Outcome>)>();
        let results = std::thread::scope(|s| {
            for _ in 0..width.min(window.len()) {
                let (tx, next) = (tx.clone(), &next);
                s.spawn(move || {
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(job) = window.get(index) else { break };
                        let mut done = vec![];
                        for argv in job {
                            let r = run_one(argv, cwd);
                            let ok = r.as_ref().is_ok_and(|f| f.ok);
                            done.push(r);
                            if !ok {
                                break;
                            }
                        }
                        let _ = tx.send((index, done));
                    }
                });
            }
            drop(tx);
            let mut all: Vec<_> = rx.into_iter().collect();
            all.sort_by_key(|r| r.0);
            all
        });
        for r in results.into_iter().flat_map(|r| r.1) {
            all_ok &= forward(r)?;
        }
    }
    Ok(all_ok)
}

/// Runs `specs` over the NUL-separated paths in `blob` and answers the exit status.
pub fn run(specs: &[Exec], blob: &[u8], threads: u64, cwd: Option<&[u8]>, batch_size: u64) -> u8 {
    let paths: Vec<&[u8]> = blob.split(|b| *b == 0).filter(|p| !p.is_empty()).collect();
    if paths.is_empty() {
        return 0;
    }
    let width = match threads {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get()),
        n => n.min(1024) as usize,
    };
    let limit = usize::try_from(batch_size).unwrap_or(usize::MAX);
    let mut code = 0;
    let runs: Vec<Vec<Vec<Vec<Vec<u8>>>>> = if specs[0].batch {
        // Every batch command receives the whole result set, one command after another.
        let split = |s: &Exec| s.batches(&paths, limit).into_iter().map(|b| vec![b]);
        specs.iter().map(|s| split(s).collect()).collect()
    } else {
        // Stacked commands run in order for each result.
        let each = |p: &&[u8]| specs.iter().map(|s| s.argv(&[p])).collect();
        vec![paths.iter().map(each).collect()]
    };
    for jobs in runs {
        match run_jobs(&jobs, width, cwd) {
            Ok(true) | Err(Stop::Closed) => {}
            Ok(false) | Err(Stop::Failed) => code = 1,
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(template: &str, path: &str) -> String {
        let mut out = vec![];
        let tokens = parse_template(template.as_bytes());
        expand(&tokens, path.as_bytes(), true, None, &mut out);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn placeholders_split_paths_like_fd() {
        assert_eq!(
            fmt("{}|{/}|{//}|{.}|{/.}", "./a/b.tar.gz"),
            "./a/b.tar.gz|b.tar.gz|./a|a/b.tar|b.tar"
        );
        assert_eq!(fmt("{//} {/}", "/x"), "/ x");
        assert_eq!(fmt("[{.}][{/.}]", "dir/..dots"), "[dir][]");
        assert_eq!(fmt("{.}", ".hidden"), ".hidden");
    }

    #[test]
    fn doubled_braces_are_literal() {
        assert_eq!(fmt("{{}} {x} {.}}", "p"), "{} {x} {.}");
    }

    #[test]
    fn batches_respect_both_limits_and_keep_every_result() {
        let e = Exec::parse(&[b"echo".to_vec()], true).unwrap();
        let long = vec![b'x'; 60_000];
        let paths = vec![&long[..]; 5];
        let b = e.batches(&paths, 0);
        assert_eq!(b.iter().map(|b| b.len() - 1).collect::<Vec<_>>(), [2, 2, 1]);
        assert_eq!(e.batches(&paths, 1).len(), 5);
    }

    #[test]
    fn a_lingering_grandchild_does_not_hold_the_output_open() {
        let start = std::time::Instant::now();
        let argv = ["/bin/sh", "-c", "sleep 20 & echo done"].map(|s| s.as_bytes().to_vec());
        let f = run_one(&argv, None).ok().unwrap();
        assert_eq!(f.stdout, b"done\n");
        assert!(start.elapsed().as_secs() < 15);
    }
}
