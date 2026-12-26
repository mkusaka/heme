//! Two files: reading them, the shortcuts for equal and binary ones, and the comparison.
use crate::compare::{Comparison, Stats};
use crate::files::{Code, Failure, File, Kind, Pair, Source, warn};
use crate::options::{Options, Style};
use crate::render::{Out, render};
use crate::sys;
use std::borrow::Cow;
use std::ops::Deref;
use std::os::fd::{AsRawFd, OwnedFd};

/// A NUL byte among this many bytes at the start makes a file binary.
const PROBE: usize = 4096;
/// Files from this size on are mapped.
const MAP_MIN: u64 = 128 * 1024;
const BLOCK: usize = 64 * 1024;

enum Data {
    Read(Vec<u8>),
    Mapped(memmap2::Mmap),
}

impl Deref for Data {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Data::Read(v) => v,
            Data::Mapped(m) => m,
        }
    }
}

fn is_binary(d: &[u8]) -> bool {
    memchr::memchr(0, &d[..d.len().min(PROBE)]).is_some()
}

fn unfinished(d: &[u8]) -> bool {
    d.last().is_some_and(|b| *b != b'\n')
}

pub fn open(path: &[u8]) -> Result<OwnedFd, i32> {
    if path.is_empty() {
        return Err(libc::ENOENT);
    }
    sys::open(path, libc::O_RDONLY, 0)
}

/// The size of an open regular file, when reading it would give that many bytes. Linux pseudo
/// files report sizes that are wrong, always without allocated blocks.
fn trusted_len(fd: &OwnedFd) -> Option<u64> {
    let st = sys::fstat(fd.as_raw_fd()).ok()?;
    let regular = st.st_mode & libc::S_IFMT == libc::S_IFREG;
    (regular && (!cfg!(target_os = "linux") || st.st_blocks > 0)).then_some(st.st_size as u64)
}

fn load(fd: &OwnedFd, len: Option<u64>) -> Result<Data, i32> {
    if len.is_some_and(|l| l >= MAP_MIN) {
        // SAFETY: the map is read only. Like any mapping it faults if another process truncates
        // the file, which the pinned version accepts too.
        if let Ok(m) = unsafe { memmap2::Mmap::map(fd) } {
            return Ok(Data::Mapped(m));
        }
    }
    sys::read_all(fd.as_raw_fd(), len.unwrap_or(0) as usize).map(Data::Read)
}

/// Reads an operand of `--apply`, or a side that is not a plain file.
pub fn read_operand(path: &[u8]) -> Result<Vec<u8>, Failure> {
    let shown = |name: &[u8]| {
        let name = if name.is_empty() { b"''" } else { name };
        let name = String::from_utf8_lossy(name).into_owned().into_bytes();
        move |e| Failure::Input(name, e)
    };
    if path == b"-" {
        return sys::read_all(0, 0).map_err(shown(b"<stdin>"));
    }
    let fd = open(path).map_err(shown(path))?;
    let size = trusted_len(&fd).unwrap_or(0);
    sys::read_all(fd.as_raw_fd(), size as usize).map_err(shown(path))
}

/// Opens a side and reports a failure.
fn open_side(f: &File) -> Option<OwnedFd> {
    open(&f.path)
        .map_err(|e| warn(&f.path, &format!(": {}", sys::message(e))))
        .ok()
}

/// Compares two descriptors block by block and stops at the first difference. `None` is an empty
/// input.
fn same_streams(p: &Pair, fds: [Option<i32>; 2]) -> Result<bool, Failure> {
    struct Side {
        buf: Vec<u8>,
        at: usize,
        end: usize,
    }
    let mut sides = [(); 2].map(|()| Side {
        buf: vec![0; BLOCK],
        at: 0,
        end: 0,
    });
    loop {
        for ((s, fd), f) in sides.iter_mut().zip(fds).zip([&p.a, &p.b]) {
            if s.at == s.end {
                s.at = 0;
                s.end = match fd {
                    None => 0,
                    Some(fd) => sys::read(fd, &mut s.buf, None)
                        .map_err(|e| Failure::Input(f.path.clone(), e))?,
                };
            }
        }
        let [a, b] = &mut sides;
        let (na, nb) = (a.end - a.at, b.end - b.at);
        let n = na.min(nb);
        if n == 0 {
            return Ok(na == nb);
        }
        if a.buf[a.at..a.at + n] != b.buf[b.at..b.at + n] {
            return Ok(false);
        }
        a.at += n;
        b.at += n;
    }
}

/// Removes carriage returns before newlines and ends the last line, as the options ask.
fn prepare<'d>(d: &'d [u8], o: &Options, script: bool) -> Cow<'d, [u8]> {
    let mut out = Cow::Borrowed(d);
    if o.strip_cr && memchr::memmem::find(d, b"\r\n").is_some() {
        let next = |i: usize| d.get(i + 1);
        let kept = (0..d.len()).filter(|i| d[*i] != b'\r' || next(*i) != Some(&b'\n'));
        out = kept.map(|i| d[i]).collect::<Vec<u8>>().into();
    }
    if script && unfinished(d) {
        out.to_mut().push(b'\n');
    }
    out
}

fn stats_line(o: &Options, p: &Pair, s: Stats) -> Code {
    let text = format!(": +{} -{} ({} unchanged)\n", s.added, s.deleted, s.equal);
    p.message(o, ["", " -> ", &text])?;
    Ok(i32::from(s.added + s.deleted > 0))
}

fn text(a: &[u8], b: &[u8], o: &Options, p: &Pair) -> Code {
    let columns = o.style == Style::Columns && !o.suppress_common && !o.brief && !o.stat;
    let stats = o.stat && !o.brief;
    let c = Comparison::new(a, b, o.rules, o.margin(), columns, stats);
    if stats {
        return stats_line(o, p, c.stats());
    }
    let changed = c.changed();
    if !changed && !columns {
        return Ok(0);
    }
    if o.brief {
        return p.differ(o);
    }
    let mut out = Out::new();
    p.preamble(&mut out, o);
    render(&mut out, &c, o)?;
    out.flush()?;
    Ok(i32::from(changed))
}

fn loaded(a: &[u8], b: &[u8], o: &Options, p: &Pair) -> Code {
    let binary = !o.text && (is_binary(a) || is_binary(b));
    let script =
        matches!(o.style, Style::Ed | Style::ForwardEd) && (!o.brief || o.ignores()) && !o.stat;
    // A script cannot say that the last line has no newline.
    let warned = script && !binary && (unfinished(a) || unfinished(b));
    let shows_equal = o.style == Style::Columns && !o.suppress_common && !binary && !o.brief;
    if !warned && !shows_equal && a == b {
        if !o.stat || o.brief {
            return Ok(0);
        }
        if binary {
            return p.identical(o);
        }
        let equal = memchr::memchr_iter(b'\n', a).count() + usize::from(unfinished(a));
        return stats_line(
            o,
            p,
            Stats {
                added: 0,
                deleted: 0,
                equal,
            },
        );
    }
    if binary || o.brief && !o.ignores() {
        return p.differ(o);
    }
    if warned {
        for (d, name) in [a, b].into_iter().zip(p.shown(o)) {
            if unfinished(d) {
                warn(name, ": No newline at end of file\n");
            }
        }
    }
    let code = text(&prepare(a, o, script), &prepare(b, o, script), o, p)?;
    Ok(if warned { 2 } else { code })
}

fn contents(o: &Options, p: &Pair) -> Code {
    let (a, b) = (&p.a, &p.b);
    let quick = o.brief && !o.ignores();
    let may_skip = !o.stat && o.style != Style::Columns;
    if a.source == Source::Stdin && b.source == Source::Stdin {
        if may_skip {
            return Ok(0);
        }
        let d = read_operand(b"-")?;
        return loaded(&d, &d, o, p);
    }
    if a.source == Source::Disk && b.source == Source::Disk {
        if may_skip && a.id == b.id {
            return Ok(0);
        }
        let plain = |f: &File| f.allocated && f.kind == Kind::File;
        if quick && a.len != b.len && plain(a) && plain(b) {
            // The sizes say enough, even when a file cannot be opened.
            return p.differ(o);
        }
        // Both are opened first, so that both failures are reported.
        let (Some(fa), Some(fb)) = (open_side(a), open_side(b)) else {
            return Ok(2);
        };
        let (na, nb) = (trusted_len(&fa), trusted_len(&fb));
        if quick {
            let sizes_differ = na.is_some() && nb.is_some() && na != nb;
            let fds = [Some(fa.as_raw_fd()), Some(fb.as_raw_fd())];
            return if sizes_differ || !same_streams(p, fds)? {
                p.differ(o)
            } else {
                Ok(0)
            };
        }
        let get = |fd, n, f: &File| load(fd, n).map_err(|e| Failure::Input(f.path.clone(), e));
        return loaded(&get(&fa, na, a)?, &get(&fb, nb, b)?, o, p);
    }
    // At least one side is standard input or missing.
    if quick {
        let mut held = None;
        let mut fd = |f: &File| match f.source {
            Source::Stdin => Ok(Some(0)),
            Source::Disk => {
                let fd = open(&f.path).map_err(|e| Failure::Input(f.path.clone(), e))?;
                Ok::<_, Failure>(Some(held.insert(fd).as_raw_fd()))
            }
            _ => Ok(None),
        };
        let fds = [fd(a)?, fd(b)?];
        return if same_streams(p, fds)? {
            Ok(0)
        } else {
            p.differ(o)
        };
    }
    let get = |f: &File| match f.source {
        Source::Missing => Ok(Vec::new()),
        _ => read_operand(&f.path),
    };
    loaded(&get(a)?, &get(b)?, o, p)
}

/// Compares two files, and reports identical ones when asked.
pub fn compare(o: &Options, p: &Pair) -> Code {
    let code = contents(o, p)?;
    if code == 0 && (!o.stat || o.brief) {
        return p.identical(o);
    }
    Ok(code)
}
