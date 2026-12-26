//! Input and output: one chunk loop for standard input and large files, and the staged file edit.
use crate::buf::Buf;
use crate::cli::Options;
#[cfg(not(test))]
use crate::entry::plain;
use crate::replace::{Engine, Scratch};
use crate::{RunStats, emit_out, os_message};
use std::ffi::OsStr;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub const STREAM_CHUNK: usize = 256 * 1024;
/// Free room a read needs at least.
const READ_SPARE: usize = 4096;

/// The standard streams, or a stand-in for them.
pub trait Stdio {
    /// Reads once into the spare room of `into`; 0 is the end.
    fn read_in(&mut self, into: &mut Buf) -> io::Result<usize>;
    fn write_out(&mut self, data: &[u8]) -> io::Result<()>;
    fn eprintln(&mut self, line: &str);
}

#[cfg(not(test))]
pub struct SystemStdio;

#[cfg(not(test))]
impl Stdio for SystemStdio {
    fn read_in(&mut self, into: &mut Buf) -> io::Result<usize> {
        into.read_from(plain(io::stdin())?)
    }

    fn write_out(&mut self, data: &[u8]) -> io::Result<()> {
        plain(io::stdout())?.write_all(data)
    }

    fn eprintln(&mut self, line: &str) {
        eprintln!("{line}");
    }
}

fn ensure_read_spare(into: &mut Buf) {
    if into.spare() < READ_SPARE {
        into.reserve(into.len().max(STREAM_CHUNK));
    }
}

/// What is left of the limit; 0 means no limit, and also that nothing is left.
pub fn stream_rem(max: u64, total: u64) -> u64 {
    max.saturating_sub(total)
}

/// What a stream remembers when it is stopped and resumed.
#[derive(Default)]
struct StreamPos {
    /// The input ended in a newline that was held back from a pattern that can match there.
    pending_eof: bool,
    at_eof: bool,
}

/// Feeds the input to `engine` in chunks of `STREAM_CHUNK` bytes, or of the longest line.
/// `emit(data, count, consumed)` gets every piece in order and may return `false` to stop.
/// Once the limit is reached the rest of the input is left to the caller.
fn stream_apply(
    engine: &Engine,
    max: u64,
    work: &mut Scratch,
    pos: &mut StreamPos,
    mut read: impl FnMut(&mut Buf) -> io::Result<usize>,
    mut emit: impl FnMut(&[u8], u64, usize) -> io::Result<bool>,
) -> io::Result<u64> {
    let mut input = Buf::with_capacity(STREAM_CHUNK);
    let (mut total, mut no_nl_to) = (0, 0);
    let (mut eof, mut done) = (false, false);
    loop {
        if !eof && !done {
            ensure_read_spare(&mut input);
            eof = read(&mut input)? == 0;
        }
        let n = input.len();
        if n == 0 {
            if !eof {
                continue;
            }
            if pos.pending_eof && !done {
                let r = engine.step_stream_chunk(&mut [], true, 0, stream_rem(max, total), work);
                if r.count > 0 {
                    total += r.count;
                    pos.at_eof = true;
                    emit(work.buf.text(), r.count, 0)?;
                }
            }
            pos.at_eof = true;
            return Ok(total);
        }
        if done {
            pos.at_eof = eof;
            emit(input.text(), 0, n)?;
            return Ok(total);
        }
        let rem = stream_rem(max, total);
        let r = engine.step_stream_chunk(input.text_mut(), eof, no_nl_to, rem, work);
        if !eof && r.consumed == 0 {
            no_nl_to = n;
            continue;
        }
        no_nl_to = 0;
        pos.pending_eof = !eof && r.set_pending_eof;
        pos.at_eof = eof;
        total += r.count;
        let data = if r.used_out {
            work.buf.text()
        } else {
            &input.text()[..r.consumed]
        };
        let go_on = emit(data, r.count, r.consumed)?;
        input.consume(r.consumed);
        done = max > 0 && total >= max;
        if !go_on || eof || done && input.is_empty() {
            return Ok(total);
        }
    }
}

pub fn stream_stdin_apply(
    engine: &Engine,
    o: &Options,
    work: &mut Scratch,
    io: &mut dyn Stdio,
    st: &mut RunStats,
) {
    let mut pos = StreamPos {
        pending_eof: engine.can_match_empty(),
        at_eof: false,
    };
    work.prev_word = false;
    let io = std::cell::RefCell::new(io);
    let mut put = |data: &[u8]| {
        if !o.json {
            emit_out(data, &mut **io.borrow_mut(), st);
        }
        !st.broken_pipe && !st.unwritable
    };
    let mut open = true;
    let read = |into: &mut Buf| io.borrow_mut().read_in(into);
    let done = stream_apply(engine, o.max, work, &mut pos, read, |data, _, _| {
        open = put(data);
        Ok(open)
    });
    let done = done.and_then(|total| {
        let mut rest = Buf::new();
        while open && !pos.at_eof {
            rest.clear();
            rest.reserve(1 << 20);
            if read(&mut rest)? == 0 {
                break;
            }
            open = put(rest.text());
        }
        Ok(total)
    });
    match done {
        Ok(total) => {
            st.scanned += 1;
            st.replacements += total;
            st.changed += u64::from(total > 0);
        }
        Err(e) => {
            let line = format!("hsd: <stdin>: {}", os_message(&e));
            io.borrow_mut().eprintln(&line);
            st.had_error = true;
        }
    }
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

    /// Replaces the target: check, mode, sync, rename, then sync the directory.
    fn commit(mut self, target: &Path, seen: &Metadata) -> io::Result<()> {
        // Do not overwrite a file that someone else put there in the meantime.
        let now = std::fs::symlink_metadata(target)?;
        if !now.is_file() || (now.dev(), now.ino()) != (seen.dev(), seen.ino()) {
            return Err(io::Error::from_raw_os_error(libc::EEXIST));
        }
        let mode = now.permissions().mode() & 0o777;
        self.file.set_permissions(PermissionsExt::from_mode(mode))?;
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

/// Replaces a file by `data` in one step.
pub fn write_file_bytes(path: &Path, seen: &Metadata, data: &[u8]) -> io::Result<()> {
    let mut s = Staged::create(path)?;
    s.file.write_all(data)?;
    s.commit(path, seen)
}

/// Copies the first `len` bytes of `path` to `to`.
fn copy_prefix(path: &Path, len: u64, to: &mut File) -> io::Result<()> {
    let mut input = File::open(path)?;
    let (mut left, mut buf) = (len, Buf::with_capacity(STREAM_CHUNK));
    while left > 0 {
        buf.clear();
        if buf.read_from(&mut input)? == 0 {
            return Err(io::Error::from_raw_os_error(libc::EIO));
        }
        let n = (buf.len() as u64).min(left);
        to.write_all(&buf.text()[..n as usize])?;
        left -= n;
    }
    Ok(())
}

/// Rewrites a large file. Nothing is written, and the file keeps its inode, until something
/// matches. Returns the number of matches even when the result could not be saved.
pub fn stream_file_apply(
    engine: &Engine,
    max: u64,
    path: &Path,
    seen: &Metadata,
    work: &mut Scratch,
) -> io::Result<(u64, io::Result<()>)> {
    let input = File::open(path)?;
    let mut clean = 0u64;
    let mut staged: Option<io::Result<Staged>> = None;
    let mut pos = StreamPos {
        pending_eof: engine.can_match_empty(),
        at_eof: false,
    };
    work.prev_word = false;
    let read = |into: &mut Buf| into.read_from(&input);
    let total = stream_apply(
        engine,
        max,
        work,
        &mut pos,
        read,
        |data, count, consumed| {
            staged = match staged.take() {
                None if count == 0 => {
                    clean += consumed as u64;
                    None
                }
                None => Some(Staged::create(path).and_then(|mut s| {
                    copy_prefix(path, clean, &mut s.file)?;
                    s.file.write_all(data)?;
                    Ok(s)
                })),
                Some(s) => Some(s.and_then(|mut s| s.file.write_all(data).map(|()| s))),
            };
            Ok(true)
        },
    )?;
    let Some(staged) = staged else {
        return Ok((total, Ok(())));
    };
    let saved = staged.and_then(|mut s| {
        let mut rest = Buf::with_capacity(STREAM_CHUNK);
        if !pos.at_eof {
            while rest.read_from(&input)? > 0 {
                s.file.write_all(rest.text())?;
                rest.clear();
            }
        }
        s.commit(path, seen)
    });
    Ok((total, saved))
}
