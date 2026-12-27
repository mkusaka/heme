//! `apps/bmd/main.blood`.
use crate::*;

pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub const READ_CHUNK: u64 = 65_536;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Dialect {
CommonMark,
Gfm,
}

#[derive(Clone, Copy, Debug)]
pub enum Output {
Html,
Ansi,
}

/// Render Markdown and GFM for a terminal or a page.
#[derive(Debug)]
pub(crate) struct Cli {
pub(crate) dialect: Option<Dialect>,
pub(crate) output: Option<Output>,
pub(crate) unsafe_html: bool,
// Preserve every spelling, including non-UTF-8, until width validation.
pub(crate) width: Vec<OsPath>,
// Check option arity even with -V, but skip value validation and file access.
pub(crate) version: bool,
pub(crate) file: Option<heme_cli::RawOperand>,
}

pub(crate) static BMD_SPEC: std::sync::LazyLock<heme_cli::Spec> = std::sync::LazyLock::new(|| heme_cli::describe::<Cli>("hmd"));

#[derive(Debug)]
pub struct Args {
pub flavor: heme_md_lib::Flavor,
pub output: Output,
pub width: u64,
pub unsafe_html: bool,
pub file: Option<OsPath>,
}

#[derive(Debug)]
pub enum Action {
Version,
Render(Args),
}

/// Accept only nonzero decimal widths: no sign or trailing characters.
pub(crate) fn positive_width(bytes: &[u8]) -> Option<u64> {
let mut at: u64 = 0;
let n = match rt::bytes::parse_u64(bytes, 10, &mut at) { Ok(v) => v, Err(rt::OneOf2::A(Malformed { .. })) => return None, Err(rt::OneOf2::B(Overflow {  })) => return None, };
if n > 0 && at == bytes.len() as u64 {
Some(n)
} else {
None
}
}

pub fn parse_raw_words(raw: &[Bytes]) -> Result<Action, heme_cli::Usage> {
let m = heme_cli::matches_bytes((*BMD_SPEC).clone(), raw)?;
let c = <Cli as heme_cli::Command>::decode(&m, heme_cli::ROOT_CMD)?;
if c.version {
return Ok(Action::Version);
}
let unsafe_html = c.unsafe_html;
let flavor: heme_md_lib::Flavor = match c.dialect {
Some(Dialect::CommonMark) => heme_md_lib::Flavor::CommonMark,
Some(Dialect::Gfm) => heme_md_lib::Flavor::Gfm,
None => heme_md_lib::Flavor::Document,
};
let output: Output = match c.output {
Some(mode) => mode,
None => if flavor == heme_md_lib::Flavor::Document {
Output::Ansi
} else {
Output::Html
},
};
let mut width: u64 = 80;
for word in c.width.iter() {
let Some(n) = positive_width(word.view_of()) else {
return Err(heme_cli::invalid(&m, heme_cli::ROOT_CMD, "width", &word.display_safe(), "a positive number", ""));
};
width = n;
}
let file: Option<OsPath> = match &c.file {
Some(op) => if op.is_stdin() {
None
} else {
Some(op.path.clone())
},
None => None,
};
Ok(Action::Render(Args { flavor, output, width, unsafe_html, file }))
}

#[derive(Debug)]
pub struct ClosedOutput {
}

pub(crate) fn write_stdout(text: &[u8]) -> Result<(), rt::OneOf2<ClosedOutput, IoError>> {
let ok = rt::sys::stdio::write_out_or_broken_pipe(text).map_err(|e| rt::OneOf2::B(e.with_path("<stdout>")))?;
if !ok {
return Err(rt::OneOf2::A(ClosedOutput {  }));
};
Ok(())
}

pub fn renderer(a: &Args) -> heme_md_lib::Renderer {
match a.output {
Output::Ansi => heme_md_lib::Renderer::ansi(a.width, a.flavor),
Output::Html => heme_md_lib::Renderer::html(heme_md_lib::Options { flavor: a.flavor, heading_ids: a.flavor == heme_md_lib::Flavor::Document, unsafe_html: a.unsafe_html }),
}
}

pub(crate) fn flush(out: &mut heme_md_lib::Out) -> Result<(), rt::OneOf2<ClosedOutput, IoError>> {
if out.view_of().is_empty() {
return Ok(());
}
write_stdout(out.view_of())?;
out.clear();
Ok(())
}

pub fn finish(r: &mut heme_md_lib::Renderer, out: &mut heme_md_lib::Out) -> Result<(), rt::OneOf2<ClosedOutput, IoError>> {
r.finish_into(out);
flush(out)
}

/// Hold back only a valid proper prefix of an incomplete UTF-8 scalar. Both pipes
/// and ordinary files can return a short read at any byte, including mid-scalar.
/// Invalid trailing bytes are released immediately so `validate_utf8` reports them.
#[inline]
pub fn chunk_end(raw: &Bytes, bytes_read: u64) -> u64 {
let s = raw;
if bytes_read == 0 {
s.len() as u64
} else {
rt::bytes::utf8_safe_prefix_len(s, s.len() as u64)
}
}

pub(crate) fn feed_chunk(r: &mut heme_md_lib::Renderer, raw: &mut Bytes, end: u64, out: &mut heme_md_lib::Out) -> Result<(), rt::OneOf2<ClosedOutput, IoError>> {
if end > 0 {
r.feed(&raw[..end as usize], out);
raw.drain(..end as usize);
}
flush(out)
}

pub fn accept_chunk(r: &mut heme_md_lib::Renderer, raw: &mut Bytes, end: u64, out: &mut heme_md_lib::Out) -> Result<(), rt::OneOf3<ClosedOutput, IoError, Malformed>> {
if end > 0 {
rt::bytes::validate_utf8(&raw[..end as usize]).map_err(rt::OneOf3::C)?;
}
feed_chunk(r, raw, end, out).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) })?;
Ok(())
}

pub(crate) const SPOOL_DIR_MODE: u32 = 448;

pub(crate) const SPOOL_FILE_MODE: u32 = 384;

pub(crate) const SPOOL_ATTEMPTS: u64 = 64;

#[derive(Debug)]
pub(crate) struct Spool {
pub(crate) dir: Str,
pub(crate) path: Str,
pub(crate) fd: Fd,
}

pub(crate) fn remove_quiet(path: &str) {
let _ = rt::sys::fs::remove(path).ok();
}

impl Spool {
pub(crate) fn close_quiet(self) {
let Spool { dir, path, fd } = self;
rt::sys::fs::close_quiet(fd);
remove_quiet(&path);
remove_quiet(&dir);
}
}

impl Spool {
/// Create an exclusive read-write scratch file through `std.sys.Fs`.
/// `create_dir_mode(..., 0o700)` is atomic and refuses any existing entry, so
/// the single `ReadWriteCreateNoFollow` descriptor stays private and replays via
/// `std.sys.Fs.read_at` without ever closing or re-opening a path.
pub(crate) fn open() -> Result<Spool, IoError> {
let flavor = rt::path::host_flavor();
let base = rt::sys::temp_dir();
let (pid, seed) = rt::sys::fs::temp_seed("hmd");
for attempt in 0..SPOOL_ATTEMPTS {
let dir = rt::os::temp_name_in(flavor, &base, "hmd", pid, seed.wrapping_add(attempt));
let created = match 'try_3: {
match rt::sys::fs::create_dir_mode(&dir, SPOOL_DIR_MODE) { Ok(v) => v, Err(e) => break 'try_3 Err(e) };
Ok(true)
} { Ok(v) => v, Err(IoError { kind: IoKind::Exists, .. }) => false, Err(e) => return Err(e.with_path(&dir)), };
if !created {
continue;
}
let path = rt::path::join_in(flavor, &dir, "spool");
let fd = match rt::sys::fs::open_mode_os(&rt::OsPath::from_str(&path), OpenHow::ReadWriteCreateNoFollow, SPOOL_FILE_MODE) { Ok(v) => v, Err(e) => {
remove_quiet(&dir);
return Err(e.with_path(&path));
}, };
let meta = match rt::sys::fs::stat_fd(fd) { Ok(v) => v, Err(e) => {
let err = e.with_path(&path);
rt::sys::fs::close_quiet(fd);
remove_quiet(&path);
remove_quiet(&dir);
return Err(err);
}, };
if !matches!(meta.kind, FileKind::File) || meta.len != 0 {
let err = rt::sys::io(IoKind::Exists, &path);
rt::sys::fs::close_quiet(fd);
return Err(err);
}
return Ok(Spool { dir, path, fd });
}
Err(rt::sys::io(IoKind::Exists, &base))
}
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadUntil {
Eof,
Deferred,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReadKind {
Seq,
At,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ChunkMode {
Validate,
Trusted,
}

/// Stream chunks from `src_fd` (or stdin when `.None`) into `r`, returning why
/// streaming stopped (`.Eof` or `.Deferred` once deferred output reaches
/// `READ_CHUNK`) and the accepted byte count. Count accepted bytes, not the
/// descriptor's offset: `raw` may still hold the leading bytes of a split UTF-8
/// scalar.
pub(crate) fn stream_chunks(src_fd: Option<&Fd>, kind: ReadKind, start: u64, path: &str, r: &mut heme_md_lib::Renderer, raw: &mut Bytes, out: &mut heme_md_lib::Out, until: ReadUntil, mode: ChunkMode, spool_fd: Option<&Fd>, spool_path: &str) -> Result<(ReadUntil, u64), rt::OneOf3<ClosedOutput, IoError, Malformed>> {
let mut pos: u64 = start;
let mut offset: u64 = 0;
loop {
let n = 'try_5: {
Ok(match src_fd {
None => match rt::sys::stdio::read_in(raw) { Ok(v) => v, Err(e) => break 'try_5 Err(e) },
Some(fd) => match kind {
ReadKind::Seq => match rt::sys::fs::read_some(*fd, raw) { Ok(v) => v, Err(e) => break 'try_5 Err(e) },
ReadKind::At => match rt::sys::fs::read_at(*fd, pos, READ_CHUNK, raw) { Ok(v) => v, Err(e) => break 'try_5 Err(e) },
},
})
}.map_err(|e| rt::OneOf3::B(e.with_path(path)))?;
pos += n;
let end = chunk_end(raw, n);
match spool_fd {
Some(dst) => {
if end > 0 {
let chunk = &raw[..end as usize];
if matches!(mode, ChunkMode::Validate) {
rt::bytes::validate_utf8(chunk).map_err(rt::OneOf3::C)?;
}
rt::sys::fs::write_all(*dst, chunk).map_err(|e| rt::OneOf3::B(e.with_path(spool_path)))?;
}
feed_chunk(r, raw, end, out).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) })?;
},
None => match mode {
ChunkMode::Validate => accept_chunk(r, raw, end, out)?,
ChunkMode::Trusted => feed_chunk(r, raw, end, out).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) })?,
},
}
offset += end;
if n == 0 {
return Ok((ReadUntil::Eof, offset));
}
if matches!(until, ReadUntil::Deferred) && r.deferred_bytes() >= READ_CHUNK {
return Ok((ReadUntil::Deferred, offset));
}
}
}

/// A definition at EOF may resolve a link at the start of a pipe. Once enough
/// output is waiting, index the remaining bytes while spooling just that
/// validated suffix, then replay it from offset 0 of the same open descriptor.
pub(crate) fn spool_stdin(r: &mut heme_md_lib::Renderer, raw: &mut Bytes, out: &mut heme_md_lib::Out) -> Result<(), rt::OneOf3<ClosedOutput, IoError, Malformed>> {
let spool = Spool::open().map_err(rt::OneOf3::B)?;
let mut spool_scope = Scoped::new(spool, Spool::close_quiet);
let spool = &mut *spool_scope;
let point = heme_md_lib::begin_index(r);
let (_, indexed) = stream_chunks(None, ReadKind::Seq, 0, "<stdin>", r, raw, out, ReadUntil::Eof, ChunkMode::Validate, Some(&spool.fd), &spool.path)?;
heme_md_lib::rewind(r, point);
let (_, replayed) = stream_chunks(Some(&spool.fd), ReadKind::At, 0, &spool.path, r, raw, out, ReadUntil::Eof, ChunkMode::Trusted, None, "")?;
if replayed < indexed {
return Err(rt::OneOf3::B(rt::sys::io(IoKind::UnexpectedEof, &spool.path)));
};
Ok(())
}

pub(crate) fn read_stdin(r: &mut heme_md_lib::Renderer, out: &mut heme_md_lib::Out) -> Result<(), rt::OneOf3<ClosedOutput, IoError, Malformed>> {
let mut raw = Bytes::with_capacity(READ_CHUNK as usize);
let (stop, _) = stream_chunks(None, ReadKind::Seq, 0, "<stdin>", r, &mut raw, out, ReadUntil::Deferred, ChunkMode::Validate, None, "")?;
if matches!(stop, ReadUntil::Deferred) {
spool_stdin(r, &mut raw, out)?;
};
Ok(())
}

pub(crate) fn read_file(path: &OsPath, r: &mut heme_md_lib::Renderer, out: &mut heme_md_lib::Out) -> Result<(), rt::OneOf3<ClosedOutput, IoError, Malformed>> {
let shown = path.display_safe();
let fd = rt::sys::fs::open_os(path, OpenHow::Read).map_err(|e| rt::OneOf3::B(e.with_path(&shown)))?;
let _fd_guard = Scoped::new(fd, rt::sys::fs::close_quiet);
let meta = rt::sys::fs::stat_fd(fd).map_err(|e| rt::OneOf3::B(e.with_path(&shown)))?;
if matches!(meta.kind, FileKind::Dir) {
return Err(rt::OneOf3::B(rt::sys::io(IoKind::IsDir, &shown)));
}
let mut raw = Bytes::with_capacity(READ_CHUNK as usize);
let until: ReadUntil = if matches!(meta.kind, FileKind::File) && meta.len > READ_CHUNK {
ReadUntil::Deferred
} else {
ReadUntil::Eof
};
let (stop, offset) = stream_chunks(Some(&fd), ReadKind::Seq, 0, &shown, r, &mut raw, out, until, ChunkMode::Validate, None, "")?;
if matches!(stop, ReadUntil::Deferred) {
let point = heme_md_lib::begin_index(r);
let (_, indexed) = stream_chunks(Some(&fd), ReadKind::Seq, 0, &shown, r, &mut raw, out, ReadUntil::Eof, ChunkMode::Validate, None, "")?;
heme_md_lib::rewind(r, point);
let (_, replayed) = stream_chunks(Some(&fd), ReadKind::At, offset, &shown, r, &mut raw, out, ReadUntil::Eof, ChunkMode::Validate, None, "")?;
if replayed < indexed {
return Err(rt::OneOf3::B(rt::sys::io(IoKind::UnexpectedEof, &shown)));
}
};
Ok(())
}

pub(crate) fn run_parsed(parsed: Result<Action, heme_cli::Usage>) -> Result<u8, rt::OneOf3<ClosedOutput, IoError, Malformed>> {
let action = match parsed {
Ok(action) => action,
Err(usage) => {
if usage.code != 0 {
return Ok(heme_cli::report(usage));
}
write_stdout(usage.message.as_bytes()).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) })?;
return Ok(0);
},
};
let Action::Render(a) = &action else {
write_stdout(rt::text(&[&"hmd ", &VERSION_TRIPLE, &"\n"]).as_bytes()).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) })?;
return Ok(0);
};
let mut r = renderer(a);
let mut out = heme_md_lib::Out::new(READ_CHUNK * 2);
match &a.file {
Some(p) => read_file(p, &mut r, &mut out)?,
None => read_stdin(&mut r, &mut out)?,
}
finish(&mut r, &mut out).map_err(|e| match e { rt::OneOf2::A(e) => rt::OneOf3::A(e), rt::OneOf2::B(e) => rt::OneOf3::B(e) })?;
Ok(0)
}

pub(crate) fn exec_parsed(parsed: Result<Action, heme_cli::Usage>) -> u8 {
match run_parsed(parsed) { Ok(v) => v, Err(rt::OneOf3::A(ClosedOutput {  })) => 0, Err(rt::OneOf3::B(IoError { kind, path })) => {
let shown: &str = if path.is_empty() {
"''"
} else {
&path
};
rt::sys::stdio::eprintln(&rt::text(&[&"hmd: ", &shown, &": ", &kind]));
2
}, Err(rt::OneOf3::C(Malformed { .. })) => {
rt::sys::stdio::eprintln("hmd: the input is not UTF-8");
2
}, }
}

pub fn exec_raw_words(raw: &[Bytes]) -> u8 {
exec_parsed(parse_raw_words(raw))
}

pub fn main() -> u8 {
{
rt::sys::process::ignore_sigpipe();
let raw = rt::os::args_bytes();
exec_raw_words(&raw)
}
}
