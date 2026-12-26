//! `-z`: gzip and zstd decode in process; bzip2, xz, lz4 and `.Z` run the system's tool.
use crate::cli::Mode;
use crate::decode::Decoder;
use crate::output::Hit;
use crate::search::{Carry, Decoded, Env, Origin, Search};
use crate::sink::{Fail, Res, Sink};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Child, Command, Stdio};

const CORRUPT: &str = "invalid compressed data";
const TRUNCATED: &str = "truncated compressed file";
const CHECKSUM: &str = "compressed file checksum mismatch";
const BAD_MAGIC: &str = "not a valid compressed file";
const TOO_LARGE: &str = "decompressed output exceeds the size cap";
const NO_TOOL: &str = "the decompression tool is not installed";
const TOOL_FAILED: &str = "the decompression tool failed";
const NOT_REGULAR: &str = "not a regular file";

/// Decoded size limit when a search needs the whole document at once.
const WHOLE_MAX: usize = 128 << 20;

const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

/// Skippable frames, which zstd and lz4 share.
fn is_skippable(head: &[u8]) -> bool {
    (0x50..0x60).contains(&head[0]) && head[1..4] == *b"\x2A\x4D\x18"
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Format {
    Gzip,
    Zstd,
    Tool(&'static str, &'static str),
}

const BZIP2: Format = Format::Tool("bzip2", "-dc");
const XZ: Format = Format::Tool("xz", "-dc");
const LZ4: Format = Format::Tool("lz4", "-dc");
const COMPRESS: Format = Format::Tool("uncompress", "-c");

fn by_name(path: &[u8]) -> Option<Format> {
    if path.ends_with(b".Z") {
        return Some(COMPRESS);
    }
    let p = path.to_ascii_lowercase();
    [
        (".gz", Format::Gzip),
        (".tgz", Format::Gzip),
        (".zst", Format::Zstd),
        (".zstd", Format::Zstd),
        (".bz2", BZIP2),
        (".tbz2", BZIP2),
        (".xz", XZ),
        (".txz", XZ),
        (".lz4", LZ4),
    ]
    .iter()
    .find(|(s, _)| p.ends_with(s.as_bytes()))
    .map(|(_, f)| *f)
}

fn detect(head: &[u8], path: &[u8]) -> Option<Format> {
    const LZ4_MAGIC: &[u8] = b"\x04\x22\x4D\x18";
    if head.starts_with(b"\x1F\x8B") {
        return Some(Format::Gzip);
    }
    let skippable = |h: &[u8]| h.len() >= 8 && is_skippable(h);
    if skippable(head) {
        // zstd and lz4 share skippable frames, so look at what follows them.
        let mut rest = head;
        while skippable(rest) {
            let n = u32::from_le_bytes([rest[4], rest[5], rest[6], rest[7]]) as usize;
            match rest.get(8 + n..) {
                Some(r) => rest = r,
                None => break,
            }
        }
        let lz4 = rest.starts_with(LZ4_MAGIC)
            || (!rest.starts_with(&ZSTD_MAGIC) && by_name(path) == Some(LZ4));
        return Some(if lz4 { LZ4 } else { Format::Zstd });
    }
    [
        (&ZSTD_MAGIC[..], Format::Zstd),
        (b"BZh", BZIP2),
        (b"\xFD7zXZ\0", XZ),
        (LZ4_MAGIC, LZ4),
        (b"\x1F\x9D", COMPRESS),
    ]
    .iter()
    .find(|(m, _)| head.starts_with(m))
    .map(|(_, f)| *f)
    .or_else(|| by_name(path))
}

/// A decoder that remembers why it stopped, so matches before the failure still print.
struct Stream {
    r: Box<dyn Read>,
    child: Option<Child>,
    failure: Option<&'static str>,
}

/// Carries a decoder's verdict through `Read`; [`verdict`] takes it out again.
fn refuse(why: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

fn verdict(e: &io::Error) -> Option<&'static str> {
    let text = e.to_string();
    [CORRUPT, TRUNCATED, CHECKSUM, BAD_MAGIC]
        .into_iter()
        .find(|w| *w == text)
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.failure.is_some() || buf.is_empty() {
            return Ok(0);
        }
        match self.r.read(buf) {
            Ok(0) => {
                if let Some(mut c) = self.child.take()
                    && !c.wait().is_ok_and(|s| s.success())
                {
                    self.failure = Some(TOOL_FAILED);
                }
                Ok(0)
            }
            Ok(n) => Ok(n),
            Err(e) => match verdict(&e) {
                None => Err(e),
                why => {
                    self.failure = why;
                    Ok(0)
                }
            },
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if let Some(c) = &mut self.child {
            // The tool may still be writing output nobody will read.
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Reads one byte, or nothing at the end.
fn byte(r: &mut impl BufRead) -> io::Result<Option<u8>> {
    let b = r.fill_buf()?.first().copied();
    r.consume(usize::from(b.is_some()));
    Ok(b)
}

fn need(r: &mut impl BufRead) -> io::Result<u8> {
    byte(r)?.ok_or_else(|| refuse(TRUNCATED))
}

fn need_u32(r: &mut impl BufRead) -> io::Result<u32> {
    Ok(u32::from_le_bytes([need(r)?, need(r)?, need(r)?, need(r)?]))
}

/// Decodes concatenated gzip members and accepts zero padding after the last one.
struct Gzip<R: BufRead> {
    r: R,
    inflate: flate2::Decompress,
    crc: flate2::Crc,
    in_member: bool,
    seen_any: bool,
}

impl<R: BufRead> Gzip<R> {
    fn new(r: R) -> Gzip<R> {
        Gzip {
            r,
            inflate: flate2::Decompress::new(false),
            crc: flate2::Crc::new(),
            in_member: false,
            seen_any: false,
        }
    }

    /// Reads a member header; returns false at the end of the input.
    fn header(&mut self) -> io::Result<bool> {
        let r = &mut self.r;
        let mut b = byte(r)?;
        while self.seen_any && b == Some(0) {
            b = byte(r)?;
        }
        let Some(first) = b else {
            return if self.seen_any {
                Ok(false)
            } else {
                Err(refuse(TRUNCATED))
            };
        };
        if first != 0x1F || need(r)? != 0x8B {
            return Err(refuse(BAD_MAGIC));
        }
        let mut crc = flate2::Crc::new();
        crc.update(&[0x1F, 0x8B]);
        let mut next = |r: &mut R| -> io::Result<u8> {
            let b = need(r)?;
            crc.update(&[b]);
            Ok(b)
        };
        if next(r)? != 8 {
            return Err(refuse(CORRUPT));
        }
        let flags = next(r)?;
        if flags & 0xE0 != 0 {
            return Err(refuse(CORRUPT));
        }
        for _ in 0..6 {
            next(r)?;
        }
        if flags & 4 != 0 {
            let n = u16::from_le_bytes([next(r)?, next(r)?]);
            for _ in 0..n {
                next(r)?;
            }
        }
        for text in [8, 16] {
            while flags & text != 0 && next(r)? != 0 {}
        }
        if flags & 2 != 0 {
            let want = u16::from_le_bytes([need(r)?, need(r)?]);
            if want != crc.sum() as u16 {
                return Err(refuse(CHECKSUM));
            }
        }
        self.inflate.reset(false);
        self.crc.reset();
        self.in_member = true;
        self.seen_any = true;
        Ok(true)
    }
}

impl<R: BufRead> Read for Gzip<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if !self.in_member && !self.header()? {
                return Ok(0);
            }
            let data = self.r.fill_buf()?;
            let eof = data.is_empty();
            let (used, made) = (self.inflate.total_in(), self.inflate.total_out());
            let status = self
                .inflate
                .decompress(data, buf, flate2::FlushDecompress::None)
                .map_err(|_| refuse(CORRUPT))?;
            let used = (self.inflate.total_in() - used) as usize;
            let made = (self.inflate.total_out() - made) as usize;
            self.r.consume(used);
            self.crc.update(&buf[..made]);
            if status == flate2::Status::StreamEnd {
                if made > 0 {
                    // Hand the bytes over before a bad trailer can hide them.
                    return Ok(made);
                }
                self.in_member = false;
                let (crc, size) = (need_u32(&mut self.r)?, need_u32(&mut self.r)?);
                if crc != self.crc.sum() || size != self.crc.amount() {
                    return Err(refuse(CHECKSUM));
                }
            } else if made > 0 {
                return Ok(made);
            } else if eof {
                return Err(refuse(TRUNCATED));
            }
        }
    }
}

/// Decodes concatenated zstd frames.
struct Zstd<R: BufRead> {
    r: Option<R>,
    frame:
        Option<Box<ruzstd::decoding::StreamingDecoder<Framed<R>, ruzstd::decoding::FrameDecoder>>>,
    seen_any: bool,
}

/// A frame's input with the magic number, which was already read, put back.
type Framed<R> = io::Chain<io::Cursor<[u8; 4]>, R>;

fn zstd_error(e: impl std::fmt::Debug) -> io::Error {
    // The library nests the I/O error several enums deep, so look for its name.
    refuse(if format!("{e:?}").contains("UnexpectedEof") {
        TRUNCATED
    } else {
        CORRUPT
    })
}

impl<R: BufRead> Read for Zstd<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if let Some(f) = &mut self.frame {
                let n = f.read(buf).map_err(zstd_error)?;
                if n > 0 {
                    return Ok(n);
                }
                let f = self.frame.take().unwrap();
                if let (Some(want), Some(got)) = (
                    f.decoder.get_checksum_from_data(),
                    f.decoder.get_calculated_checksum(),
                ) && want != got
                {
                    return Err(refuse(CHECKSUM));
                }
                self.r = Some(f.into_inner().into_inner().1);
            }
            let Some(mut r) = self.r.take() else {
                return Ok(0);
            };
            let Some(first) = byte(&mut r)? else {
                return if self.seen_any {
                    Ok(0)
                } else {
                    Err(refuse(TRUNCATED))
                };
            };
            let mut magic = [first, 0, 0, 0];
            for m in &mut magic[1..] {
                *m = need(&mut r)?;
            }
            self.seen_any = true;
            if is_skippable(&magic) {
                let n = u64::from(need_u32(&mut r)?);
                if io::copy(&mut (&mut r).take(n), &mut io::sink())? < n {
                    return Err(refuse(TRUNCATED));
                }
                self.r = Some(r);
                continue;
            }
            if magic != ZSTD_MAGIC {
                return Err(refuse(BAD_MAGIC));
            }
            let input = io::Cursor::new(magic).chain(r);
            let f = ruzstd::decoding::StreamingDecoder::new(input).map_err(zstd_error)?;
            self.frame = Some(Box::new(f));
        }
    }
}

fn decoder(format: Format, input: Box<dyn Read>, tool_input: Option<File>) -> Res<Stream> {
    let r = BufReader::with_capacity(1 << 16, input);
    let mut child = None;
    let r: Box<dyn Read> = match format {
        Format::Gzip => Box::new(Gzip::new(r)),
        Format::Zstd => Box::new(Zstd {
            r: Some(r),
            frame: None,
            seen_any: false,
        }),
        Format::Tool(name, flag) => {
            let stdin = tool_input.ok_or(Fail::Zip(TOOL_FAILED))?;
            let mut c = Command::new(name)
                .arg(flag)
                .stdin(stdin)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| {
                    Fail::Zip(if e.kind() == io::ErrorKind::NotFound {
                        NO_TOOL
                    } else {
                        TOOL_FAILED
                    })
                })?;
            let out = c.stdout.take().unwrap();
            child = Some(c);
            Box::new(out)
        }
    };
    Ok(Stream {
        r,
        child,
        failure: None,
    })
}

fn search(
    env: Env,
    path: &[u8],
    binary: Decoded,
    mut d: Stream,
    carry: &mut Carry,
    sink: &mut Sink,
) -> Res<Hit> {
    let o = env.o;
    let hit = if o.multiline || o.null_data {
        let mut raw = vec![];
        (&mut d)
            .take(WHOLE_MAX as u64 + 1)
            .read_to_end(&mut raw)
            .map_err(Fail::Read)?;
        if raw.len() > WHOLE_MAX {
            return Err(Fail::Zip(TOO_LARGE));
        }
        let binary = (!o.text).then_some(binary);
        whole(env, path, binary, decode(env, &raw), carry, sink)?
    } else {
        let origin = if binary == Decoded::Walked {
            Origin::Walked
        } else {
            Origin::Explicit
        };
        let hit = Search::new(env, path, origin, carry, sink).run_decoded(&mut d, binary)?;
        if o.mode == Mode::List && hit.matched {
            // A damaged tail is still reported after the path was found.
            io::copy(&mut d, &mut io::sink()).map_err(Fail::Read)?;
        }
        hit
    };
    match d.failure {
        Some(why) => Err(Fail::Zip(why)),
        None => Ok(hit),
    }
}

fn decode(env: Env, raw: &[u8]) -> Vec<u8> {
    let (mut dec, skip) = Decoder::sniff(env.o.encoding, raw);
    let mut text = vec![];
    dec.decode(&raw[skip..], true, &mut text);
    text
}

fn whole(
    env: Env,
    path: &[u8],
    binary: Option<Decoded>,
    text: Vec<u8>,
    carry: &mut Carry,
    sink: &mut Sink,
) -> Res<Hit> {
    let nul = binary.is_some() && memchr::memchr(0, &text).is_some();
    if env.o.multiline && !nul {
        return crate::multiline::text(env, path, Origin::Explicit, &text, carry, sink);
    }
    Search::new(env, path, Origin::Explicit, carry, sink).whole(&text, binary)
}

/// Searches `path` decoded, or returns nothing when it is not compressed.
pub fn file(
    env: Env,
    path: &[u8],
    origin: Origin,
    carry: &mut Carry,
    sink: &mut Sink,
) -> Res<Option<Hit>> {
    let named = by_name(path).is_some();
    // O_NONBLOCK keeps a FIFO from blocking the open before it can be refused.
    let opened = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(crate::os::path(path));
    let mut f = match opened {
        Ok(f) => f,
        Err(e) if named => return Err(Fail::Read(e)),
        Err(_) => return Ok(None),
    };
    let meta = f.metadata().map_err(Fail::Read)?;
    if !meta.is_file() {
        return Err(Fail::Zip(NOT_REGULAR));
    }
    let mut head = vec![];
    (&mut f)
        .take(16)
        .read_to_end(&mut head)
        .map_err(Fail::Read)?;
    f.rewind().map_err(Fail::Read)?;
    let Some(format) = detect(&head, path) else {
        return Ok(None);
    };
    if env.o.limit == Some(0) {
        return Ok(Some(Hit::default()));
    }
    let tool = f.try_clone().map_err(Fail::Read)?;
    let d = decoder(format, Box::new(f), Some(tool))?;
    let binary = match origin {
        Origin::Walked => Decoded::Walked,
        Origin::Explicit => Decoded::Explicit,
    };
    search(env, path, binary, d, carry, sink).map(Some)
}

pub fn stdin(env: Env, r: &mut dyn Read, carry: &mut Carry, sink: &mut Sink) -> Res<Hit> {
    const PATH: &[u8] = b"<stdin>";
    let mut data = vec![];
    r.read_to_end(&mut data).map_err(Fail::Read)?;
    let head = data[..data.len().min(16)].to_vec();
    let Some(format) = detect(&head, b"-") else {
        let binary = (!env.o.text && !env.o.null_data).then_some(Decoded::Skip);
        // Only records are decoded here, as in bgrep.
        if env.o.null_data {
            data = decode(env, &data);
        }
        return whole(env, PATH, binary, data, carry, sink);
    };
    let tool = match format {
        Format::Tool(..) => Some(spool(&data).map_err(Fail::Read)?),
        _ => None,
    };
    let d = decoder(format, Box::new(io::Cursor::new(data)), tool)?;
    search(env, PATH, Decoded::Skip, d, carry, sink)
}

/// An unlinked temporary file holding `data`, because the tools want a descriptor to read.
fn spool(data: &[u8]) -> io::Result<File> {
    let dir = std::env::temp_dir();
    for n in 0..100 {
        let p = dir.join(format!("hgrep-{}-{n}", std::process::id()));
        let opened = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&p);
        match opened {
            Ok(mut f) => {
                std::fs::remove_file(&p)?;
                f.write_all(data)?;
                f.rewind()?;
                return Ok(f);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}
