//! Operands: what they are, and the walk over two directories.
use crate::content;
use crate::options::Options;
use crate::render::{Out, quote};
use crate::rows::{BOLD, colored};
use crate::sys;
use std::cmp::Ordering;

/// A failure on standard output or on a named input.
#[derive(Debug)]
pub enum Failure {
    Stdout(i32),
    Input(Vec<u8>, i32),
}

impl From<i32> for Failure {
    fn from(e: i32) -> Failure {
        Failure::Stdout(e)
    }
}

pub type Code = Result<i32, Failure>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Disk,
    Stdin,
    /// Not there. With `-N` it reads as an empty file.
    Missing,
    Failed(i32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    File,
    Dir,
    Symlink,
    Other,
}

#[derive(Clone)]
pub struct File {
    pub path: Vec<u8>,
    pub source: Source,
    pub kind: Kind,
    /// Device and inode.
    pub id: (u64, u64),
    /// Seconds and nanoseconds.
    modified: (i64, i64),
    pub len: u64,
    mode: u32,
    pub allocated: bool,
}

pub struct Pair {
    pub a: File,
    pub b: File,
    /// Found in a directory, not named on the command line.
    pub child: bool,
}

pub fn warn(name: &[u8], text: &str) {
    sys::warn(&[b"hdiff: ", name, text.as_bytes(), b"\n"].concat());
}

impl File {
    pub fn absent(path: Vec<u8>, source: Source) -> File {
        File {
            path,
            source,
            kind: Kind::File,
            id: (0, 0),
            modified: (0, 0),
            len: 0,
            mode: 0,
            allocated: false,
        }
    }

    pub fn inspect(path: Vec<u8>, o: &Options) -> File {
        if path == b"-" {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            let now = now.unwrap_or_default();
            return File {
                modified: (now.as_secs() as i64, i64::from(now.subsec_nanos())),
                ..File::absent(path, Source::Stdin)
            };
        }
        let st = match sys::stat(&path, !o.no_dereference) {
            Ok(st) => st,
            Err(libc::ENOENT) => return File::absent(path, Source::Missing),
            Err(e) => return File::absent(path, Source::Failed(e)),
        };
        #[allow(clippy::unnecessary_cast)]
        let mode = st.st_mode as u32;
        File {
            path,
            source: Source::Disk,
            kind: match st.st_mode & libc::S_IFMT {
                libc::S_IFREG => Kind::File,
                libc::S_IFDIR => Kind::Dir,
                libc::S_IFLNK => Kind::Symlink,
                _ => Kind::Other,
            },
            id: (st.st_dev as u64, st.st_ino),
            modified: (st.st_mtime, st.st_mtime_nsec),
            len: st.st_size.max(0) as u64,
            mode,
            allocated: st.st_blocks > 0,
        }
    }

    fn kind_name(&self) -> &'static str {
        match self.kind {
            Kind::Dir => "directory",
            Kind::Symlink => "symbolic link",
            Kind::File if self.len == 0 => "regular empty file",
            Kind::File => "regular file",
            Kind::Other => match self.mode & 0o170000 {
                0o010000 => "fifo",
                0o020000 => "character special file",
                0o060000 => "block special file",
                0o140000 => "socket",
                _ => "unknown file type",
            },
        }
    }

    fn timestamp(&self, context: bool) -> String {
        const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let (t, offset) = sys::local_time(self.modified.0);
        let year = i64::from(t.tm_year) + 1900;
        let time = format!("{:02}:{:02}:{:02}", t.tm_hour, t.tm_min, t.tm_sec);
        if context {
            let day = DAYS[t.tm_wday as usize % 7];
            let month = MONTHS[t.tm_mon as usize % 12];
            return format!("{day} {month} {:2} {time} {year}", t.tm_mday);
        }
        let sign = if offset < 0 { '-' } else { '+' };
        let minutes = offset.abs() / 60;
        format!(
            "{year}-{:02}-{:02} {time}.{:09} {sign}{:02}{:02}",
            t.tm_mon + 1,
            t.tm_mday,
            self.modified.1,
            minutes / 60,
            minutes % 60
        )
    }
}

/// The name of a file in a header, quoted when it holds white space, quotes or special bytes.
pub fn push_name(out: &mut Out, name: &[u8]) {
    let plain = |b: &u8| (b'!'..127).contains(b) && !matches!(b, b'"' | b'\\');
    if name.iter().all(plain) {
        out.bytes(name);
    } else {
        quote(&mut out.buf, name);
    }
}

impl Pair {
    /// The label or the path of each side.
    pub fn shown<'p>(&'p self, o: &'p Options) -> [&'p [u8]; 2] {
        let label = |i: usize| o.labels.get(i).map(|l| &l[..]);
        [
            label(0).unwrap_or(&self.a.path),
            label(1).unwrap_or(&self.b.path),
        ]
    }

    pub fn message(&self, o: &Options, parts: [&str; 3]) -> Result<(), i32> {
        let [a, b] = self.shown(o);
        let line = [
            parts[0].as_bytes(),
            a,
            parts[1].as_bytes(),
            b,
            parts[2].as_bytes(),
        ];
        sys::write_all(sys::STDOUT, &line.concat())
    }

    pub fn identical(&self, o: &Options) -> Code {
        if o.report_identical {
            self.message(o, ["Files ", " and ", " are identical\n"])?;
        }
        Ok(0)
    }

    pub fn differ(&self, o: &Options) -> Code {
        let what = if o.brief { "Files " } else { "Binary files " };
        self.message(o, [what, " and ", " differ\n"])?;
        Ok(1)
    }

    /// The lines before the first hunk.
    pub fn preamble(&self, out: &mut Out, o: &Options) {
        use crate::options::Style;
        if self.child {
            out.text("diff");
            out.bytes(&o.switches);
            for name in self.shown(o) {
                out.text(" ");
                push_name(out, name);
            }
            out.text("\n");
        }
        let context = o.style == Style::Context;
        if !context && o.style != Style::Unified {
            return;
        }
        let marks = if context {
            ["*** ", "--- "]
        } else {
            ["--- ", "+++ "]
        };
        for (i, f) in [&self.a, &self.b].into_iter().enumerate() {
            let mut title = Out::new();
            if let Some(l) = o.labels.get(i) {
                title.bytes(l);
            } else {
                push_name(&mut title, &f.path);
                title.text("\t");
                title.text(&f.timestamp(context));
            }
            colored(&mut out.buf, o.look.color, BOLD, |out| {
                out.extend_from_slice(marks[i].as_bytes());
                // A line break in a label must not start another header line.
                if memchr::memchr2(b'\n', b'\r', &title.buf).is_some() {
                    quote(out, &title.buf);
                } else {
                    out.extend_from_slice(&title.buf);
                }
            });
            out.text("\n");
        }
    }
}

fn input_error(f: &File) {
    let text = match f.source {
        Source::Failed(e) => sys::message(e),
        _ => sys::message(libc::ENOENT),
    };
    warn(&f.path, &format!(": {text}"));
}

/// `dir/name`, with one slash between them.
pub fn entry(dir: &[u8], name: &[u8]) -> Vec<u8> {
    let mut d = dir;
    while d.len() > 1 && d.ends_with(b"//") {
        d = &d[..d.len() - 1];
    }
    let slash: &[u8] = if d.is_empty() || d.ends_with(b"/") {
        b""
    } else {
        b"/"
    };
    [d, slash, name].concat()
}

/// The sorted names in a directory; `None` after reporting an error.
fn names(f: &File) -> Option<Vec<Vec<u8>>> {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    if f.source == Source::Missing {
        return Some(Vec::new());
    }
    let read = || -> std::io::Result<Vec<Vec<u8>>> {
        let dir = std::fs::read_dir(std::ffi::OsStr::from_bytes(&f.path))?;
        dir.map(|e| Ok(e?.file_name().into_vec())).collect()
    };
    match read() {
        Ok(mut v) => {
            v.sort_unstable();
            Some(v)
        }
        Err(e) => {
            let text = e.raw_os_error().map_or_else(|| e.to_string(), sys::message);
            warn(&f.path, &format!(": {text}"));
            None
        }
    }
}

/// The directory pairs being walked, to stop at loops.
type Ancestors = Vec<[(u64, u64); 2]>;

fn only_in(dir: &File, name: &[u8]) -> Code {
    let line = [b"Only in ", &dir.path[..], b": ", name, b"\n"].concat();
    sys::write_all(sys::STDOUT, &line)?;
    Ok(1)
}

/// `side` is `Less` for a name only the first directory has, `Greater` for the second.
fn child(o: &Options, p: &Pair, name: &[u8], side: Ordering, up: &mut Ancestors) -> Code {
    let look = |dir: &File, absent: bool| {
        let path = entry(&dir.path, name);
        if absent {
            return File::absent(path, Source::Missing);
        }
        let mut f = File::inspect(path, o);
        if f.source == Source::Missing {
            // The name exists, so this is a dangling link and not an empty file.
            f.source = Source::Failed(libc::ENOENT);
        }
        f
    };
    let alone = match side {
        Ordering::Less => Some(&p.a),
        Ordering::Greater => Some(&p.b),
        Ordering::Equal => None,
    };
    if let Some(dir) = alone
        && !o.new_file
    {
        return only_in(dir, name);
    }
    let a = look(&p.a, side == Ordering::Greater);
    let b = look(&p.b, side == Ordering::Less);
    let present = if side == Ordering::Greater { &b } else { &a };
    if let Some(dir) = alone
        && present.kind == Kind::Other
    {
        return only_in(dir, name);
    }
    dispatch(o, &Pair { a, b, child: true }, up)
}

fn directories(o: &Options, p: &Pair, up: &mut Ancestors) -> Code {
    if p.child && !o.recursive {
        let (a, b) = (&p.a.path[..], &p.b.path[..]);
        let line = [b"Common subdirectories: ", a, b" and ", b, b"\n"].concat();
        sys::write_all(sys::STDOUT, &line)?;
        return Ok(0);
    }
    let (missing_a, missing_b) = (p.a.source == Source::Missing, p.b.source == Source::Missing);
    if p.a.id == p.b.id && !missing_a && !missing_b {
        return Ok(0);
    }
    let loop_a = missing_a || up.iter().any(|u| u[0] == p.a.id);
    let loop_b = missing_b || up.iter().any(|u| u[1] == p.b.id);
    if loop_a && loop_b {
        let f = if missing_a { &p.b } else { &p.a };
        warn(&f.path, ": recursive directory loop");
        return Ok(2);
    }
    let (left, right) = (names(&p.a), names(&p.b));
    let (Some(left), Some(right)) = (left, right) else {
        return Ok(2);
    };
    up.push([p.a.id, p.b.id]);
    let mut status = 0;
    let (mut i, mut j) = (0, 0);
    while i < left.len() || j < right.len() {
        let side = match (left.get(i), right.get(j)) {
            (Some(a), Some(b)) => a.cmp(b),
            (Some(_), None) => Ordering::Less,
            _ => Ordering::Greater,
        };
        let name = if side == Ordering::Greater {
            &right[j]
        } else {
            &left[i]
        };
        let code = match child(o, p, name, side, up) {
            // An unreadable input does not end the walk; a failed output does.
            Err(Failure::Input(path, e)) => {
                warn(&path, &format!(": {}", sys::message(e)));
                2
            }
            r => r?,
        };
        status = status.max(code);
        i += usize::from(side != Ordering::Greater);
        j += usize::from(side != Ordering::Less);
    }
    up.pop();
    Ok(status)
}

fn links(o: &Options, p: &Pair) -> Code {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let target = |f: &File| {
        let path = std::ffi::OsStr::from_bytes(&f.path);
        let r = std::fs::read_link(path);
        r.map(|t| t.into_os_string().into_vec())
            .map_err(|e| Failure::Input(f.path.clone(), e.raw_os_error().unwrap_or(libc::EIO)))
    };
    if target(&p.a)? == target(&p.b)? {
        return p.identical(o);
    }
    let (a, b) = (&p.a.path[..], &p.b.path[..]);
    let line = [b"Symbolic links ", a, b" and ", b, b" differ\n"].concat();
    sys::write_all(sys::STDOUT, &line)?;
    Ok(1)
}

fn dispatch(o: &Options, p: &Pair, up: &mut Ancestors) -> Code {
    let sides = [&p.a, &p.b];
    let missing = |f: &File| f.source == Source::Missing;
    let failed = |f: &File| matches!(f.source, Source::Failed(_));
    if sides.iter().any(|f| failed(f)) {
        for f in sides {
            if failed(f) || !p.child && missing(f) {
                input_error(f);
            }
        }
        return Ok(2);
    }
    let link = |f: &File| f.kind == Kind::Symlink;
    let any_missing = sides.iter().any(|f| missing(f));
    if any_missing
        && (!o.new_file || sides.iter().all(|f| missing(f)) || sides.iter().any(|f| link(f)))
    {
        for f in sides.into_iter().filter(|f| missing(f)) {
            input_error(f);
        }
        return Ok(2);
    }
    let dir = |f: &File| f.kind == Kind::Dir;
    if sides.iter().all(|f| dir(f) || missing(f)) {
        return directories(o, p, up);
    }
    if sides.iter().all(|f| link(f)) {
        return links(o, p);
    }
    let odd = |f: &&File| dir(f) || link(f) || p.child && f.kind != Kind::File;
    if sides.iter().any(odd) {
        let middle = format!(" is a {} while file ", p.a.kind_name());
        let end = format!(" is a {}\n", p.b.kind_name());
        p.message(o, ["File ", &middle, &end])?;
        return Ok(1);
    }
    content::compare(o, p)
}

pub fn run(o: &Options) -> Code {
    let mut a = File::inspect(o.operands[0].clone(), o);
    let mut b = File::inspect(o.operands[1].clone(), o);
    let there = |f: &File| matches!(f.source, Source::Disk | Source::Stdin);
    if there(&a) && there(&b) && (a.kind == Kind::Dir) != (b.kind == Kind::Dir) {
        if a.source == Source::Stdin || b.source == Source::Stdin {
            warn(b"", "cannot compare '-' to a directory");
            return Ok(2);
        }
        // A directory stands for the file of the same name in it.
        let (dir, file) = if a.kind == Kind::Dir {
            (&mut a, &b)
        } else {
            (&mut b, &a)
        };
        let trimmed = file
            .path
            .iter()
            .rposition(|b| *b != b'/')
            .map_or(0, |i| i + 1);
        let path = &file.path[..trimmed];
        let name = &path[memchr::memrchr(b'/', path).map_or(0, |i| i + 1)..];
        *dir = File::inspect(entry(&dir.path, name), o);
        if dir.source == Source::Missing {
            input_error(dir);
            return Ok(2);
        }
    }
    dispatch(o, &Pair { a, b, child: false }, &mut Vec::new())
}
