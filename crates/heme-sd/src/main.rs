//! `hsd`: find and replace in streams and files, a port of Blood's `blood-sd`.
#![cfg_attr(not(test), no_main)]

mod buf;
mod class;
mod cli;
mod compile;
mod entry;
mod litchain;
mod literal;
mod needle;
mod pivot;
mod preview;
mod regex;
mod replace;
mod simd;
mod stream;
#[cfg(test)]
mod tests;

use buf::Buf;
use cli::{Command, Options, Target};
use preview::Parts;
use replace::{Engine, Error, Found, Scratch};
use std::ffi::OsStr;
use std::fs::{File, FileType, Metadata};
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use stream::{STREAM_CHUNK, Stdio, stream_file_apply, stream_stdin_apply, write_file_bytes};

#[derive(Default)]
struct RunStats {
    scanned: u64,
    changed: u64,
    replacements: u64,
    had_error: bool,
    broken_pipe: bool,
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

fn emit_out(data: &[u8], io: &mut dyn Stdio, st: &mut RunStats) {
    if data.is_empty() || st.broken_pipe {
        return;
    }
    match io.write_out(data) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => st.broken_pipe = true,
        Err(e) => {
            io.eprintln(&format!("hsd: stdout: <stdout> {}", os_message(&e)));
            st.had_error = true;
            st.unwritable = true;
        }
    }
}

/// Why a file is not edited (or previewed), if so.
fn unsafe_file_reason(t: FileType, preview: bool) -> Option<&'static str> {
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

fn stat_checked_file(path: &Path, preview: bool) -> Result<Metadata, String> {
    let fail = |e: io::Error| os_message(&e);
    let meta = std::fs::symlink_metadata(path).map_err(fail)?;
    let mut why = unsafe_file_reason(meta.file_type(), preview);
    if why.is_none() && meta.is_symlink() {
        let target = std::fs::metadata(path).map_err(fail)?;
        why = unsafe_file_reason(target.file_type(), true);
    }
    why.map_or(Ok(meta), |why| Err(why.into()))
}

/// Reads a file into memory that held an earlier one.
fn read_again(path: &Path, into: &mut Vec<u8>) -> io::Result<()> {
    into.clear();
    let mut file = File::open(path)?;
    let len = usize::try_from(file.metadata()?.len()).unwrap_or(0);
    if into.capacity() < len {
        // The old block goes first, so that both never exist together.
        *into = vec![];
        into.reserve_exact(len);
    }
    file.read_to_end(into)?;
    Ok(())
}

/// The state of a run besides its options.
struct Run<'a> {
    engine: Engine,
    io: &'a mut dyn Stdio,
    work: Scratch,
    /// The preview of a file, or of all files for `--json`.
    diff: Vec<u8>,
    /// What else a preview builds. Like `diff`, it keeps its memory for the next file.
    found: Found,
    parts: Parts,
    input: Vec<u8>,
    st: RunStats,
}

impl Run<'_> {
    fn preview(&mut self, o: &Options, label: &str, d: &[u8]) {
        self.st.scanned += 1;
        self.engine
            .preview(d, o.max, &mut self.work, &mut self.found);
        let found = &self.found;
        if found.spans.is_empty() {
            return;
        }
        self.st.replacements += found.spans.len() as u64;
        self.st.changed += 1;
        if !o.json {
            self.diff.clear();
        }
        preview::append_preview(
            &mut self.diff,
            label.as_bytes(),
            d,
            found,
            &self.engine,
            &mut self.parts,
        );
        if !o.json {
            emit_out(&self.diff, self.io, &mut self.st);
        }
    }

    fn process_stdin(&mut self, o: &Options) -> Result<(), String> {
        if !o.preview && self.engine.can_stream() {
            stream_stdin_apply(&self.engine, o, &mut self.work, self.io, &mut self.st);
            return Ok(());
        }
        let mut input = Buf::new();
        loop {
            if input.spare() < 4096 {
                input.reserve(input.len().max(65536));
            }
            if self.io.read_in(&mut input).map_err(|e| os_message(&e))? == 0 {
                break;
            }
        }
        if o.preview {
            self.preview(o, "<stdin>", input.text());
            return Ok(());
        }
        let count = self
            .engine
            .replace_bytes(input.text(), o.max, &mut self.work);
        self.st.scanned += 1;
        self.st.replacements += count;
        self.st.changed += u64::from(count > 0);
        if !o.json {
            let out = if count > 0 { &self.work.buf } else { &input };
            emit_out(out.text(), self.io, &mut self.st);
        }
        Ok(())
    }

    fn process_file(&mut self, o: &Options, raw: &[u8]) -> Result<(), String> {
        let path = Path::new(OsStr::from_bytes(raw));
        let fail = |e: io::Error| os_message(&e);
        let meta = stat_checked_file(path, o.preview)?;
        if o.preview {
            let mut d = std::mem::take(&mut self.input);
            let read = read_again(path, &mut d);
            if read.is_ok() {
                self.preview(o, &shown(raw), &d);
            }
            self.input = d;
            return read.map_err(fail);
        }
        let large = meta.len() > STREAM_CHUNK as u64;
        let (count, saved) = if large && self.engine.can_stream() {
            stream_file_apply(&self.engine, o.max, path, &meta, &mut self.work).map_err(fail)?
        } else {
            let mut d = std::fs::read(path).map_err(fail)?;
            let patched = self.engine.try_patch_in_place(&mut d, o.max);
            let count =
                patched.unwrap_or_else(|| self.engine.replace_bytes(&d, o.max, &mut self.work));
            let data = match patched {
                Some(_) => &d,
                None => self.work.buf.text(),
            };
            let saved = if count > 0 {
                write_file_bytes(path, &meta, data)
            } else {
                Ok(())
            };
            (count, saved)
        };
        self.st.scanned += 1;
        self.st.replacements += count;
        saved.map_err(fail)?;
        self.st.changed += u64::from(count > 0);
        Ok(())
    }
}

fn run_options(o: &Options, io: &mut dyn Stdio) -> Result<bool, String> {
    let engine = compile::compile_engine(&o.find, &o.replace, o.fixed, o.flags).map_err(|e| {
        let (kind, r) = match e {
            Error::Regex(r) => ("regex", r),
            Error::Template(r) => ("replacement", r),
        };
        format!("invalid {kind}: {} (bytes {}..{})", r.why, r.from, r.to)
    })?;
    let mut run = Run {
        engine,
        io,
        work: Scratch::default(),
        diff: vec![],
        found: Found::default(),
        parts: Parts::default(),
        input: vec![],
        st: RunStats::default(),
    };
    for t in &o.targets {
        if run.st.broken_pipe {
            break;
        }
        let (name, result) = match t {
            Target::File(p) => (shown(p), run.process_file(o, p)),
            Target::Stdin => ("<stdin>".into(), run.process_stdin(o)),
        };
        if let Err(why) = result {
            run.io.eprintln(&format!("hsd: {name}: {why}"));
            run.st.had_error = true;
        }
    }
    if o.json {
        let st = &run.st;
        let preview = o.preview.then_some(&run.diff[..]);
        let text = preview::format_json(st.scanned, st.changed, st.replacements, preview);
        emit_out(&text, run.io, &mut run.st);
    }
    Ok(!run.st.had_error)
}

fn run_raw(args: Vec<Vec<u8>>, io: &mut dyn Stdio) -> u8 {
    let result = cli::parse(args).and_then(|c| match c {
        Command::Run(o) => run_options(&o, io),
        Command::Print(text) => {
            let mut st = RunStats::default();
            emit_out(text.as_bytes(), io, &mut st);
            Ok(!st.had_error)
        }
    });
    match result {
        Ok(ok) => 2 * u8::from(!ok),
        Err(e) => {
            io.eprintln(&format!("hsd: {e}"));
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
    libc::c_int::from(run_raw(args, &mut stream::SystemStdio))
}
