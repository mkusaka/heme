//! The `.idx` sidecar: byte offsets of every `stride`-th data record, trusted
//! only while the source file is provably unchanged.
//!
//! Little-endian layout, identical to upstream's: magic, version and dialect
//! (16 bytes), eleven `u64` fields, the offsets, and an XXH64 checksum of
//! everything before it.
use crate::cli::Options;
use crate::fault::{Fault, Res, io, shown, usage};
use crate::out::Out;
use crate::parallel;
use crate::sinks::{Offsets, Slice};
use crate::stream::{Pieces, Source, Stream};
use std::ffi::OsString;
use std::fs::{File, Metadata, OpenOptions, Permissions};
use std::io::{Read, Write};
use std::os::unix::fs::{FileExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub const MAX_STRIDE: u64 = 1_000_000;
const DEFAULT_STRIDE: u64 = 256;
const MAGIC: &[u8; 8] = b"BCSVX1\0\0";
const VERSION: u8 = 4;
const HEAD: usize = 104;
const MAX_BYTES: u64 = 128 << 20;
const MAX_CHECKPOINTS: u64 = (MAX_BYTES - HEAD as u64 - 8) / 8;

pub struct Sidecar {
    pub rows: u64,
    pub columns: u64,
    stride: u64,
    bom: u64,
    data: u64,
    pub offsets: Vec<u64>,
}

/// Everything about the source and the options that must still match.
struct Identity {
    dialect: [u8; 8],
    size: u64,
    mtime: u64,
    ctime: u64,
    inode: u64,
    hash: u64,
}

fn nanos(sec: i64, nsec: i64) -> u64 {
    match (u64::try_from(sec), u64::try_from(nsec)) {
        (Ok(s), Ok(n)) => s.saturating_mul(1_000_000_000).saturating_add(n),
        _ => 0,
    }
}

impl Identity {
    fn of(file: &File, meta: &Metadata, o: &Options) -> std::io::Result<Identity> {
        let mut head = vec![0; meta.len().min(4096) as usize];
        file.read_exact_at(&mut head, 0)?;
        // FNV-1a.
        let hash = head.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
        });
        let flags = u8::from(o.comment.is_some())
            | u8::from(o.headers) << 1
            | u8::from(o.dialect.strict) << 2
            | u8::from(o.bom) << 3;
        let comment = o.comment.unwrap_or(0);
        Ok(Identity {
            dialect: [
                VERSION,
                o.dialect.delim,
                o.dialect.quote,
                comment,
                flags,
                0,
                0,
                0,
            ],
            size: meta.len(),
            mtime: nanos(meta.mtime(), meta.mtime_nsec()),
            ctime: nanos(meta.ctime(), meta.ctime_nsec()),
            inode: meta.ino(),
            hash,
        })
    }
}

fn checksum(body: &[u8]) -> u64 {
    xxhash_rust::xxh64::xxh64(body, 0)
}

fn checkpoints(rows: u64, stride: u64) -> u64 {
    rows.div_ceil(stride)
}

impl Sidecar {
    fn encode(&self, id: &Identity, max_field: u64) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEAD + 8 * self.offsets.len() + 8);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&id.dialect);
        let fields = [
            id.size,
            id.mtime,
            self.stride,
            self.rows,
            self.columns,
            self.bom,
            self.data,
            id.hash,
            max_field,
            id.ctime,
            id.inode,
        ];
        for v in fields.iter().chain(&self.offsets) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let sum = checksum(&out);
        out.extend_from_slice(&sum.to_le_bytes());
        out
    }

    /// `None` for anything stale, foreign or damaged.
    fn decode(raw: &[u8], id: &Identity, max_field: u64) -> Option<Sidecar> {
        let (body, sum) = raw.split_last_chunk::<8>()?;
        let (head, rest) = body.split_first_chunk::<16>()?;
        if head[..8] != *MAGIC
            || head[8..] != id.dialect
            || checksum(body) != u64::from_le_bytes(*sum)
        {
            return None;
        }
        let (words, []) = rest.as_chunks::<8>() else {
            return None;
        };
        let words: Vec<u64> = words.iter().map(|w| u64::from_le_bytes(*w)).collect();
        let (fields, offsets) = words.split_first_chunk::<11>()?;
        let [
            size,
            mtime,
            stride,
            rows,
            columns,
            bom,
            data,
            hash,
            built_max,
            ctime,
            inode,
        ] = *fields;
        let ok = (size, mtime, hash, ctime, inode)
            == (id.size, id.mtime, id.hash, id.ctime, id.inode)
            && (1..=max_field).contains(&built_max)
            && (1..=MAX_STRIDE).contains(&stride)
            && (bom == 0 || bom == 3)
            && (bom..=size).contains(&data)
            && offsets.len() as u64 == checkpoints(rows, stride)
            && offsets.first().is_none_or(|o| *o == data)
            && offsets.last().is_none_or(|o| *o < size)
            && offsets.is_sorted_by(|a, b| a < b);
        ok.then(|| Sidecar {
            rows,
            columns,
            stride,
            bom,
            data,
            offsets: offsets.to_vec(),
        })
    }

    /// The sidecar next to `path`, if it can be trusted.
    pub fn load(file: &File, path: &Path, o: &Options) -> Option<Sidecar> {
        let meta = file.metadata().ok().filter(Metadata::is_file)?;
        let side = default_path(path);
        // A symlink in its place is ignored, as upstream does.
        std::fs::symlink_metadata(&side)
            .ok()
            .filter(Metadata::is_file)?;
        let mut side = File::open(side).ok()?;
        let side_meta = side.metadata().ok().filter(Metadata::is_file)?;
        if !(HEAD as u64 + 8..=MAX_BYTES).contains(&side_meta.len()) {
            return None;
        }
        let id = Identity::of(file, &meta, o).ok()?;
        // An edit in the clock tick of the index write could leave equal stamps.
        if id.ctime >= nanos(side_meta.mtime(), side_meta.mtime_nsec()) {
            return None;
        }
        let mut raw = Vec::new();
        side.read_to_end(&mut raw).ok()?;
        Sidecar::decode(&raw, &id, o.dialect.max_field)
    }

    /// `slice` by seeking to the nearest checkpoint.
    pub fn slice(&self, file: &File, o: &Options) -> Res<()> {
        let range = |at, end| {
            Ok::<_, Fault>(Pieces::new(Source::Range {
                file: file.try_clone().map_err(io("<file>"))?,
                at,
                end,
            }))
        };
        let start = o.start.unwrap_or(0);
        let rows = self
            .rows
            .saturating_sub(start)
            .min(o.len.unwrap_or(u64::MAX));
        let skip = start % self.stride;
        let mut sink = Slice::new(o.dialect, o.comment, skip, Some(rows), Out::stdout());
        if o.headers && self.data > self.bom {
            let mut head = Slice::new(o.dialect, o.comment, 0, Some(1), sink.out);
            let mut stream = Stream::at(o.dialect, o.comment, self.bom, 1);
            stream.drain(&mut range(self.bom, self.data)?, &mut head)?;
            sink.out = head.out;
        }
        if rows > 0 {
            let from = self.offsets[(start / self.stride) as usize];
            let end = file.metadata().map_err(io("<file>"))?.len();
            let mut pieces = range(from, end)?;
            let mut stream = Stream::at(o.dialect, o.comment, from, 1);
            while !sink.done() && !pieces.eof {
                stream.feed(pieces.next(false)?, false, &mut sink)?;
            }
            if !sink.done() {
                stream.feed(&[], true, &mut sink)?;
            }
        }
        sink.out.flush()
    }
}

fn default_path(path: &Path) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(".idx");
    name.into()
}

fn too_large(name: &str, stride: u64) -> Fault {
    let limit =
        format!("index for {name} exceeds {MAX_BYTES} bytes ({MAX_CHECKPOINTS} checkpoints)");
    Fault::Usage(if stride < MAX_STRIDE {
        format!("{limit} at --stride {stride}; increase --stride (up to {MAX_STRIDE})")
    } else {
        format!("{limit} even at maximum --stride {MAX_STRIDE}")
    })
}

/// `index`: scans the whole file, then publishes the sidecar atomically.
pub fn build(o: &Options, path: &Path) -> Res<()> {
    let name = shown(path);
    let file = File::open(path).map_err(io(&name))?;
    let meta = file.metadata().map_err(io(&name))?;
    if !meta.is_file() {
        return usage(format!("'index' requires a regular file: {name}"));
    }
    let id = Identity::of(&file, &meta, o)
        .or_else(|_| usage(format!("failed to read header sample of {name}")))?;
    let stride = o.stride.unwrap_or(DEFAULT_STRIDE);
    let range = |at| {
        Ok::<_, Fault>(Pieces::new(Source::Range {
            file: file.try_clone().map_err(io(&name))?,
            at,
            end: meta.len(),
        }))
    };

    // The first record decides the column count and where the data starts.
    let mut stream = Stream::new(o.dialect, o.comment, o.bom);
    let mut pieces = range(0)?;
    let (header, line, data) = loop {
        let eof = pieces.eof;
        let piece = if eof { &[] } else { pieces.next(false)? };
        if let Some((header, found)) = stream.header(piece, eof)? {
            if !found || o.headers {
                break (header, None, None);
            }
            let start = stream.offset - header.data.len() as u64;
            let line = header.line;
            break (header, Some(line), Some(start));
        }
    };
    if o.headers {
        loop {
            let eof = pieces.eof;
            let piece = if eof { &[] } else { pieces.next(false)? };
            if stream.settle(piece, eof) {
                break;
            }
        }
    }
    let data = data.unwrap_or(stream.offset);
    let line = line.unwrap_or(stream.line);
    let head = Offsets {
        stride,
        rows: 0,
        offsets: vec![],
    };
    let columns = header.spans.len();
    let done = if o.jobs > 1 && data < meta.len() {
        parallel::offsets(&file, meta.len(), data, columns, stride, MAX_CHECKPOINTS, o)
    } else {
        None
    };
    let found = match done {
        Some(found) => found,
        None => {
            let mut sink = head;
            Stream::at(o.dialect, o.comment, data, line).drain(&mut range(data)?, &mut sink)?;
            sink
        }
    };
    let after = file.metadata().map_err(io(&name))?;
    let stamp = |m: &Metadata| {
        (
            m.len(),
            m.mtime(),
            m.mtime_nsec(),
            m.ctime(),
            m.ctime_nsec(),
        )
    };
    if stamp(&after) != stamp(&meta) {
        return usage(format!(
            "{name} changed while it was being indexed; run hcsv index again"
        ));
    }
    if checkpoints(found.rows, stride) > MAX_CHECKPOINTS {
        return Err(too_large(&name, stride));
    }
    let bom = if o.bom {
        let mut head = [0; 3];
        u64::from(file.read_exact_at(&mut head, 0).is_ok() && head == *b"\xEF\xBB\xBF") * 3
    } else {
        0
    };
    let sidecar = Sidecar {
        rows: found.rows,
        columns: columns as u64,
        stride,
        bom,
        data,
        offsets: found.offsets,
    };
    let target = o.output.clone().unwrap_or_else(|| default_path(path));
    publish(&target, &sidecar.encode(&id, o.dialect.max_field)).map_err(io(&target))
}

/// Writes a sibling temporary file and renames it over `path`, keeping the
/// permissions of a file that it replaces.
fn publish(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let old = std::fs::symlink_metadata(path)
        .ok()
        .filter(Metadata::is_file);
    let Some(leaf) = path.file_name() else {
        return Err(std::io::Error::from_raw_os_error(if path.is_dir() {
            libc::EISDIR
        } else {
            libc::EINVAL
        }));
    };
    let mut name = OsString::from(".");
    name.push(leaf);
    name.push(format!(".tmp-{}", std::process::id()));
    let tmp = path.with_file_name(name);
    let write = || {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(bytes)?;
        if let Some(old) = &old {
            f.set_permissions(Permissions::from_mode(old.mode() & 0o777))?;
        }
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    };
    write().inspect_err(|_| {
        // Nothing useful can be done if this fails too.
        let _ = std::fs::remove_file(&tmp);
    })
}
