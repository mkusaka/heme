//! `-c`: verification of checksum lists.
use crate::digest::{
    Alg, Digest, digest_fd, digest_if_regular, digest_many, digest_path, open_list,
};
use crate::{Options, Source, push_path, report, sys};
use std::ffi::c_int;
use std::os::fd::AsRawFd;

/// Longer lines are reported as malformed without being kept in memory.
const MAX_LINE: usize = 1024 * 1024;
const READ: usize = 256 * 1024;
const FLUSH: usize = 8 * 1024;
const BAD_LINE: &str = "improperly formatted checksum line";

#[derive(PartialEq, Eq, Debug)]
struct Record {
    want: Digest,
    path: Vec<u8>,
    /// Set by the tagged format only.
    alg: Option<Alg>,
}

fn hex(text: &[u8]) -> Option<Digest> {
    let mut out = [0; 32];
    for (o, pair) in out.iter_mut().zip(text.as_chunks::<2>().0) {
        let digit = |b: u8| (b as char).to_digit(16);
        *o = (digit(pair[0])? << 4 | digit(pair[1])?) as u8;
    }
    Some(out)
}

fn unescape(name: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(name.len());
    let mut it = name.iter();
    while let Some(&b) = it.next() {
        out.push(match b {
            b'\\' => match it.next()? {
                b'\\' => b'\\',
                b'n' => b'\n',
                b'r' => b'\r',
                _ => return None,
            },
            b => b,
        });
    }
    Some(out)
}

/// `<hex>  <path>`, `<hex> *<path>` or `ALG (<path>) = <hex>`; a leading backslash means that the
/// path is escaped.
fn parse(line: &[u8]) -> Option<Record> {
    if memchr::memchr(0, line).is_some() {
        return None;
    }
    let line = line.trim_ascii_start_blanks();
    let (escaped, body) = match line.strip_prefix(b"\\") {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let gnu = || {
        let (digest, rest) = body.split_at_checked(64)?;
        let path = rest.strip_prefix(b"  ").or(rest.strip_prefix(b" *"))?;
        (!path.is_empty()).then_some(())?;
        Some((hex(digest)?, path, None))
    };
    let tagged = || {
        let (alg, rest) = [(Alg::Blake3, b"BLAKE3 ("), (Alg::Sha256, b"SHA256 (")]
            .into_iter()
            .find_map(|(a, p)| Some((a, body.strip_prefix(p)?)))?;
        let (rest, digest) = rest.split_at_checked(rest.len().checked_sub(64)?)?;
        let path = rest.strip_suffix(b") = ")?;
        (!path.is_empty()).then_some(())?;
        Some((hex(digest)?, path, Some(alg)))
    };
    let (want, path, alg) = gnu().or_else(tagged)?;
    let path = if escaped {
        unescape(path)?
    } else {
        path.to_vec()
    };
    Some(Record { want, path, alg })
}

trait Blanks {
    fn trim_ascii_start_blanks(&self) -> &[u8];
}
impl Blanks for [u8] {
    fn trim_ascii_start_blanks(&self) -> &[u8] {
        let n = self
            .iter()
            .take_while(|b| matches!(b, b' ' | b'\t'))
            .count();
        &self[n..]
    }
}

enum Event {
    Verify {
        want: Digest,
        path: Vec<u8>,
        alg: Alg,
    },
    Malformed {
        line: u64,
        text: String,
    },
}

/// Verdicts. A reader that leaves silences them, but the exit code still tells the result.
struct Verdicts {
    fd: c_int,
    buf: Vec<u8>,
    limit: usize,
    silenced: bool,
}

impl Verdicts {
    fn flush(&mut self) -> Result<(), i32> {
        let r = if self.silenced {
            Ok(())
        } else {
            sys::write_all(self.fd, &self.buf)
        };
        self.buf.clear();
        match r {
            Err(libc::EPIPE) => {
                self.silenced = true;
                Ok(())
            }
            r => r,
        }
    }
    fn push(&mut self, path: &[u8], verdict: &str) -> Result<(), i32> {
        if self.silenced {
            return Ok(());
        }
        push_path(&mut self.buf, path);
        self.buf.extend_from_slice(b": ");
        self.buf.extend_from_slice(verdict.as_bytes());
        self.buf.push(b'\n');
        if self.buf.len() >= self.limit {
            self.flush()?;
        }
        Ok(())
    }
}

struct List<'a> {
    opts: &'a Options,
    label: &'a [u8],
    from_stdin: bool,
    line: u64,
    good: u64,
    failed: u64,
    malformed: u64,
    events: Vec<Event>,
}

impl List<'_> {
    fn malformed(&mut self, text: String) {
        let line = self.line;
        self.events.push(Event::Malformed { line, text });
    }

    fn feed(&mut self, line: &[u8]) {
        self.line += 1;
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() || line[0] == b'#' {
            return;
        }
        let Some(r) = parse(line) else {
            return self.malformed(BAD_LINE.into());
        };
        match (self.opts.alg, r.alg) {
            (Some(want), Some(got)) if want != got => self.malformed(format!(
                "{BAD_LINE} (expected {}, got {})",
                want.name(),
                got.name()
            )),
            _ if self.from_stdin && r.path == b"-" => self.malformed(BAD_LINE.into()),
            (set, tag) => self.events.push(Event::Verify {
                want: r.want,
                path: r.path,
                alg: tag.or(set).unwrap_or(Alg::Blake3),
            }),
        }
    }

    /// Hashes regular files in parallel, then reports everything in list order.
    fn settle(&mut self, out: &mut Verdicts) -> Result<(), i32> {
        let events = std::mem::take(&mut self.events);
        let ready = digest_many(&events, |e| match e {
            Event::Verify { path, alg, .. } => Some((path, *alg)),
            Event::Malformed { .. } => None,
        });
        for (e, ready) in events.iter().zip(ready) {
            let (want, path, alg) = match e {
                Event::Verify { want, path, alg } => (want, path, *alg),
                Event::Malformed { line, text } => {
                    self.malformed += 1;
                    out.flush()?;
                    report(self.label, &format!("{line}: {text}"));
                    continue;
                }
            };
            let got = match ready.or_else(|| digest_if_regular(path, alg)) {
                Some(r) => r,
                None => {
                    // This may block, so show what is known first.
                    out.flush()?;
                    if path == b"-" {
                        digest_fd(0, alg)
                    } else {
                        digest_path(path, alg)
                    }
                }
            };
            match got {
                Ok(d) if d == *want => {
                    self.good += 1;
                    if !self.opts.quiet {
                        out.push(path, "OK")?;
                    }
                }
                Ok(_) => {
                    self.failed += 1;
                    out.push(path, "FAILED")?;
                }
                Err(e) => {
                    self.failed += 1;
                    out.flush()?;
                    report(path, &sys::message(e));
                    out.push(path, "FAILED open or read")?;
                }
            }
        }
        Ok(())
    }
}

fn check_list(opts: &Options, src: &Source, out: &mut Verdicts) -> Result<i32, i32> {
    let opened = match src {
        Source::Stdin => None,
        Source::File(p) => match open_list(p) {
            Ok(fd) => Some(fd),
            Err(e) => {
                out.flush()?;
                report(p, &sys::message(e));
                return Ok(2);
            }
        },
    };
    let fd = opened.as_ref().map_or(0, |f| f.as_raw_fd());
    let mut list = List {
        opts,
        label: match src {
            Source::Stdin => b"-",
            Source::File(p) => p,
        },
        from_stdin: opened.is_none(),
        line: 0,
        good: 0,
        failed: 0,
        malformed: 0,
        events: Vec::new(),
    };
    let mut buf = vec![0; READ];
    // The start of a line whose end has not been read, and whether it already grew too long.
    let mut pending: Vec<u8> = Vec::new();
    let mut too_long = false;
    loop {
        let n = match sys::read(fd, &mut buf, None) {
            Ok(n) => n,
            Err(e) => {
                out.flush()?;
                report(list.label, &sys::message(e));
                return Ok(2);
            }
        };
        if n == 0 {
            break;
        }
        for part in buf[..n].split_inclusive(|b| *b == b'\n') {
            let (text, ended) = match part.strip_suffix(b"\n") {
                Some(t) => (t, true),
                None => (part, false),
            };
            if !too_long && pending.len() + text.len() > MAX_LINE {
                too_long = true;
                // Only the first byte still matters: it tells a comment.
                pending.extend_from_slice(&text[..text.len().min(1)]);
                pending.truncate(1);
            } else if !too_long && !(ended && pending.is_empty()) {
                pending.extend_from_slice(text);
            }
            if !ended {
                continue;
            }
            if too_long {
                end_long_line(&mut list, &pending);
            } else if pending.is_empty() {
                list.feed(text);
            } else {
                list.feed(&pending);
            }
            pending.clear();
            too_long = false;
        }
        list.settle(out)?;
    }
    if too_long {
        end_long_line(&mut list, &pending);
    } else if !pending.is_empty() {
        list.feed(&pending);
    }
    list.settle(out)?;
    if list.good + list.failed + list.malformed == 0 {
        out.flush()?;
        report(list.label, "no properly formatted checksum lines found");
        return Ok(1);
    }
    Ok(i32::from(list.failed + list.malformed > 0))
}

fn end_long_line(list: &mut List, first: &[u8]) {
    list.line += 1;
    if first != b"#" {
        list.malformed(BAD_LINE.into());
    }
}

/// The worst result over all lists: 2 for an unreadable list, 1 for a failed check.
pub fn check_all(opts: &Options, sources: &[Source]) -> Result<i32, i32> {
    let mut out = Verdicts {
        fd: sys::STDOUT,
        buf: Vec::new(),
        limit: if sys::is_tty(sys::STDOUT) { 0 } else { FLUSH },
        silenced: false,
    };
    let mut code = 0;
    for s in sources {
        code = code.max(check_list(opts, s, &mut out)?);
    }
    out.flush()?;
    Ok(code)
}

#[cfg(test)]
mod bhash_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_line_format() {
        let h = "aB".repeat(32);
        let ok = |line: String, path: &[u8], alg| {
            let want = Record {
                want: [0xAB; 32],
                path: path.to_vec(),
                alg,
            };
            assert_eq!(parse(line.as_bytes()), Some(want), "{line}");
        };
        ok(format!("{h}  a b"), b"a b", None);
        ok(format!(" \t{h} *f"), b"f", None);
        ok(format!("\\{h}  a\\\\\\n\\r"), b"a\\\n\r", None);
        ok(
            format!("SHA256 (a) = b) = {h}"),
            b"a) = b",
            Some(Alg::Sha256),
        );
        ok(format!("\\BLAKE3 (\\n) = {h}"), b"\n", Some(Alg::Blake3));
        for bad in [
            format!("{h}  "),
            format!("{h} x"),
            format!("{h}  a\0"),
            format!("\\{h}  a\\t"),
            format!("\\{h}  a\\"),
            format!("BLAKE3 () = {h}"),
            format!("MD5 (a) = {h}"),
            format!("g{}  a", &h[1..]),
            String::new(),
        ] {
            assert_eq!(parse(bad.as_bytes()), None, "{bad}");
        }
    }
}
