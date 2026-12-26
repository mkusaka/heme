//! `hsd`: find and replace in streams and files, a port of Blood's `blood-sd`.
#![cfg_attr(not(test), no_main)]

mod cli;
mod entry;
mod matcher;
mod pattern;
mod pike;
mod preview;
mod replace;

use cli::{Command, Options, Target};
use entry::plain;
use replace::{Error, Replacer, Streaming};
use std::ffi::OsStr;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

const CHUNK: usize = 256 * 1024;

#[derive(Default)]
struct Stats {
    scanned: u64,
    changed: u64,
    replacements: u64,
    failed: bool,
    closed: bool,
    /// Standard output cannot be written, so there is no point in going on with a stream.
    unwritable: bool,
}

/// The message for the errno alone, as Blood words it.
fn os_message(e: &io::Error) -> String {
    let code = e.raw_os_error().unwrap_or(match e.kind() {
        // std rejects a NUL in a path before the system call.
        io::ErrorKind::InvalidInput => libc::EINVAL,
        _ => libc::EIO,
    });
    let code = if code == libc::EPERM {
        libc::EACCES
    } else {
        code
    };
    let text = io::Error::from_raw_os_error(code).to_string();
    match text.rfind(" (os error ") {
        Some(p) => text[..p].to_string(),
        None => text,
    }
}

/// A path for messages: ill-formed bytes show as `\xNN`.
fn shown(path: &[u8]) -> String {
    let mut out = String::new();
    for chunk in path.utf8_chunks() {
        out.push_str(chunk.valid());
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out
}

fn print(data: &[u8], st: &mut Stats) {
    if data.is_empty() || st.closed {
        return;
    }
    // Go around `Stdout`'s line buffer: the data already comes in large pieces.
    let r = plain(io::stdout()).and_then(|mut f| f.write_all(data));
    match r {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => st.closed = true,
        Err(e) => {
            eprintln!("hsd: stdout: <stdout> {}", os_message(&e));
            st.failed = true;
            st.unwritable = true;
        }
    }
}

/// Splits input into pieces that can be rewritten on their own.
struct Pieces<R> {
    input: R,
    buf: Vec<u8>,
    /// How far `buf` is known to hold no newline.
    searched: usize,
    eof: bool,
    started: bool,
    streaming: Streaming,
    can_match_empty: bool,
}

struct Piece {
    /// Bytes to rewrite, at the front of the buffer.
    body: usize,
    /// Bytes to consume; more than `body` when the final newline was held back.
    total: usize,
}

impl<R: Read> Pieces<R> {
    fn new(input: R, r: &Replacer) -> Self {
        Self {
            input,
            buf: vec![],
            searched: 0,
            eof: false,
            started: false,
            streaming: r.streaming,
            can_match_empty: r.can_match_empty,
        }
    }

    fn next(&mut self) -> io::Result<Option<Piece>> {
        loop {
            if self.eof {
                // The empty line after the last newline still matches an empty pattern.
                if self.buf.is_empty() && !self.can_match_empty || self.started {
                    return Ok(None);
                }
                self.started = true;
                let n = self.buf.len();
                return Ok(Some(Piece { body: n, total: n }));
            }
            if self.streaming != Streaming::Whole
                && let Some(p) = memchr::memrchr(b'\n', &self.buf[self.searched..])
            {
                let total = self.searched + p + 1;
                let held = usize::from(self.streaming == Streaming::LinesWithoutEnd);
                return Ok(Some(Piece {
                    body: total - held,
                    total,
                }));
            }
            self.searched = self.buf.len();
            self.fill()?;
        }
    }

    fn fill(&mut self) -> io::Result<()> {
        let len = self.buf.len();
        self.buf.resize(len + len.max(CHUNK), 0);
        let n = loop {
            match self.input.read(&mut self.buf[len..]) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                r => break r,
            }
        };
        self.buf.truncate(len + n.as_ref().map_or(0, |n| *n));
        self.eof = n? == 0;
        Ok(())
    }

    fn consume(&mut self, n: usize) {
        self.buf.drain(..n);
        self.searched = 0;
    }
}

/// Rewrites a stream. `emit` receives every piece in order with the number of replacements in
/// it, and may stop the run by returning `false`.
fn rewrite<R: Read>(
    r: &mut Replacer,
    max: u64,
    pieces: &mut Pieces<R>,
    mut emit: impl FnMut(&[u8], u64) -> io::Result<bool>,
) -> io::Result<u64> {
    let mut total = 0;
    let mut out = vec![];
    while let Some(p) = pieces.next()? {
        let spent = max > 0 && total >= max;
        let mut n = 0;
        if !spent {
            out.clear();
            n = r.apply(&pieces.buf[..p.body], max.saturating_sub(total), &mut out);
            total += n;
        }
        let go_on = if n > 0 {
            out.extend_from_slice(&pieces.buf[p.body..p.total]);
            emit(&out, n)?
        } else {
            emit(&pieces.buf[..p.total], 0)?
        };
        if !go_on {
            break;
        }
        pieces.consume(p.total);
    }
    Ok(total)
}

// ---- Files ----

/// A temporary next to its target. It is removed unless it was renamed into place.
struct Staged {
    file: File,
    tmp: PathBuf,
    done: bool,
}

impl Staged {
    fn create(target: &Path) -> io::Result<Self> {
        let leaf = target
            .file_name()
            .ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))?;
        let pid = std::process::id();
        let mut last = io::Error::from_raw_os_error(libc::EEXIST);
        for n in 0..64 {
            let suffix = format!(".heme-tmp-{pid}-{n}");
            let mut name = b".".to_vec();
            // Keep the whole name within NAME_MAX, without cutting a character in half.
            let mut keep = leaf.len().min(254 - suffix.len());
            while keep < leaf.len() && keep > 0 && leaf.as_bytes()[keep] & 0xc0 == 0x80 {
                keep -= 1;
            }
            name.extend_from_slice(&leaf.as_bytes()[..keep]);
            name.extend_from_slice(suffix.as_bytes());
            let tmp = target.with_file_name(OsStr::from_bytes(&name));
            let opened = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&tmp);
            match opened {
                Ok(file) => {
                    return Ok(Self {
                        file,
                        tmp,
                        done: false,
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => last = e,
                Err(e) => return Err(e),
            }
        }
        Err(last)
    }

    /// Creates a temporary holding the first `prefix` bytes of the target, then `data`.
    fn start(target: &Path, prefix: u64, data: &[u8]) -> io::Result<Self> {
        let mut s = Self::create(target)?;
        let mut original = File::open(target)?.take(prefix);
        if io::copy(&mut original, &mut s.file)? < prefix {
            return Err(io::Error::from_raw_os_error(libc::EIO));
        }
        s.file.write_all(data)?;
        Ok(s)
    }

    /// Replaces the target: sync, rename, then sync the directory.
    fn commit(mut self, target: &Path, mode: u32) -> io::Result<()> {
        self.file
            .set_permissions(PermissionsExt::from_mode(mode & 0o777))?;
        self.file.sync_all()?;
        std::fs::rename(&self.tmp, target)?;
        self.done = true;
        let dir = match target.parent() {
            Some(d) if !d.as_os_str().is_empty() => d,
            _ => Path::new("."),
        };
        match File::open(dir)?.sync_all() {
            // Some file systems cannot sync a directory at all.
            Err(e) if matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOTSUP)) => Ok(()),
            r => r,
        }
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.done {
            let _ = std::fs::remove_file(&self.tmp);
        }
    }
}

/// Rewrites one file. Nothing is written, and the file keeps its inode, until something matches.
/// Returns the number of matches even when the result could not be saved.
fn edit_file(
    r: &mut Replacer,
    max: u64,
    path: &Path,
    seen: &Metadata,
) -> io::Result<(u64, io::Result<()>)> {
    let input = File::open(path)?;
    let mut prefix = 0u64;
    let mut staged: Option<io::Result<Staged>> = None;
    let mut pieces = Pieces::new(&input, r);
    let total = rewrite(r, max, &mut pieces, |data, n| {
        staged = match staged.take() {
            None if n == 0 => {
                prefix += data.len() as u64;
                None
            }
            None => Some(Staged::start(path, prefix, data)),
            Some(s) => Some(s.and_then(|mut s| s.file.write_all(data).map(|()| s))),
        };
        Ok(true)
    })?;
    let saved = match staged {
        None => Ok(()),
        Some(s) => s.and_then(|s| {
            // Do not overwrite a file that someone else put there in the meantime.
            let now = std::fs::symlink_metadata(path)?;
            if !now.is_file() || (now.dev(), now.ino()) != (seen.dev(), seen.ino()) {
                return Err(io::Error::from_raw_os_error(libc::EEXIST));
            }
            s.commit(path, now.permissions().mode())
        }),
    };
    Ok((total, saved))
}

/// Why a file is not edited (or previewed), if so.
fn refusal(m: &Metadata, preview: bool) -> Option<&'static str> {
    let t = m.file_type();
    if t.is_dir() {
        Some("is_dir")
    } else if preview || t.is_file() {
        None
    } else if t.is_symlink() {
        Some("refusing to replace symlink")
    } else {
        Some("not a regular file")
    }
}

// ---- Targets ----

fn run_stdin(r: &mut Replacer, o: &Options, st: &mut Stats) -> io::Result<()> {
    let input = plain(io::stdin())?;
    let mut pieces = Pieces::new(input, r);
    let n = rewrite(r, o.max, &mut pieces, |data, _| {
        if !o.json {
            print(data, st);
        }
        Ok(!st.closed && !st.unwritable)
    })?;
    st.scanned += 1;
    st.replacements += n;
    st.changed += u64::from(n > 0);
    Ok(())
}

fn preview_input(
    r: &mut Replacer,
    o: &Options,
    label: &str,
    input: &mut dyn Read,
    json: &mut Vec<u8>,
    st: &mut Stats,
) -> io::Result<()> {
    let mut data = vec![];
    input.read_to_end(&mut data)?;
    st.scanned += 1;
    let hits = r.hits(&data, o.max);
    if hits.is_empty() {
        return Ok(());
    }
    st.replacements += hits.len() as u64;
    st.changed += 1;
    if o.json {
        preview::diff(json, label.as_bytes(), &data, &hits, r);
    } else {
        let mut out = vec![];
        preview::diff(&mut out, label.as_bytes(), &data, &hits, r);
        print(&out, st);
    }
    Ok(())
}

fn run_file(
    r: &mut Replacer,
    o: &Options,
    raw: &[u8],
    json: &mut Vec<u8>,
    st: &mut Stats,
) -> Result<(), String> {
    let path = Path::new(OsStr::from_bytes(raw));
    let fail = |e: io::Error| os_message(&e);
    let meta = std::fs::symlink_metadata(path).map_err(fail)?;
    if let Some(why) = refusal(&meta, o.preview) {
        return Err(why.into());
    }
    if o.preview {
        if meta.is_symlink()
            && let Some(why) = refusal(&std::fs::metadata(path).map_err(fail)?, true)
        {
            return Err(why.into());
        }
        let mut f = File::open(path).map_err(fail)?;
        return preview_input(r, o, &shown(raw), &mut f, json, st).map_err(fail);
    }
    let (n, saved) = edit_file(r, o.max, path, &meta).map_err(fail)?;
    st.scanned += 1;
    st.replacements += n;
    saved.map_err(fail)?;
    st.changed += u64::from(n > 0);
    Ok(())
}

fn run(o: &Options) -> Result<bool, String> {
    let mut r = Replacer::new(&o.find, &o.replace, o.fixed, o.flags).map_err(|e| {
        let (kind, r) = match e {
            Error::Regex(r) => ("regex", r),
            Error::Template(r) => ("replacement", r),
        };
        format!("invalid {kind}: {} (bytes {}..{})", r.why, r.from, r.to)
    })?;
    let (mut st, mut json) = (Stats::default(), vec![]);
    for t in &o.targets {
        if st.closed {
            break;
        }
        let (name, result) = match t {
            Target::File(p) => (shown(p), run_file(&mut r, o, p, &mut json, &mut st)),
            Target::Stdin => {
                let name = "<stdin>".to_string();
                let done = if o.preview {
                    plain(io::stdin()).and_then(|mut input| {
                        preview_input(&mut r, o, &name, &mut input, &mut json, &mut st)
                    })
                } else {
                    run_stdin(&mut r, o, &mut st)
                };
                (name, done.map_err(|e| os_message(&e)))
            }
        };
        if let Err(why) = result {
            eprintln!("hsd: {name}: {why}");
            st.failed = true;
        }
    }
    if o.json {
        let text = preview::json(
            st.scanned,
            st.changed,
            st.replacements,
            o.preview.then_some(&json[..]),
        );
        print(&text, &mut st);
    }
    Ok(!st.failed)
}

fn start(args: Vec<Vec<u8>>) -> u8 {
    let result = cli::parse(args).and_then(|c| match c {
        Command::Run(o) => run(&o),
        Command::Print(text) => {
            let mut st = Stats::default();
            print(text.as_bytes(), &mut st);
            Ok(!st.failed)
        }
    });
    match result {
        Ok(ok) => 2 * u8::from(!ok),
        Err(e) => {
            eprintln!("hsd: {e}");
            2
        }
    }
}

/// The C entry point; see `entry.rs` for why it is not Rust's.
///
/// # Safety
///
/// `argv` must point to `argc` valid NUL-terminated strings, as the system guarantees.
#[cfg(not(test))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(argc: libc::c_int, argv: *const *const libc::c_char) -> libc::c_int {
    entry::prepare();
    // SAFETY: the caller passes the process arguments.
    let args = unsafe { entry::arguments(argc, argv) };
    libc::c_int::from(start(args))
}

#[cfg(test)]
mod tests {
    #[test]
    fn exit_codes() {
        let start = |a: &[&str]| super::start(a.iter().map(|a| a.as_bytes().to_vec()).collect());
        assert_eq!(start(&["--bogus"]), 2);
        assert_eq!(start(&["-p", "a", "b", "/dev/null"]), 0);
    }
}
