//! The `.idx` sidecar: byte offsets of every `stride`-th data record, trusted
//! only while the source file is provably unchanged. It makes `count` a lookup
//! and `slice` a seek, and gives `--jobs` exact stripes.
//!
//! Little-endian layout, identical to upstream's: magic, version and dialect
//! (16 bytes), eleven `u64` fields, the offsets, and an XXH64 checksum of
//! everything before it.
use crate::cli::{Command, Input, Opts};
use crate::fault::{Fault, Res, io, shown, usage};
use crate::host::{Host, IndexJob, read_exact_at, retry};
use crate::ops::parallel::FoundRows;
use crate::ops::plain::scan_lines;
use crate::ops::sinks::Slice;
use crate::ops::stream::{CHUNK, whole_lines};
use crate::out::{self, Out, write_row};
use heme_csv::{self as csv, NoopSink, Options, StreamReader, StreamStep};
use std::ffi::OsString;
use std::fs::{File, Metadata, OpenOptions, Permissions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub const MAX_STRIDE: usize = 1_000_000;
const DEFAULT_STRIDE: usize = 256;
const MAGIC: &[u8; 8] = b"BCSVX1\0\0";
pub const VERSION: u8 = 4;
pub const HEAD: usize = 104;
pub const CHECKSUM: usize = 8;
pub const MIN_BYTES: usize = HEAD + CHECKSUM;
pub const MAX_BYTES: usize = 128 << 20;
pub const MAX_CHECKPOINTS: usize = (MAX_BYTES - MIN_BYTES) / 8;
/// How much of the source is hashed.
const SAMPLE: usize = 4096;

#[derive(Debug)]
pub struct Index {
    pub rows: usize,
    pub columns: usize,
    stride: usize,
    pub bom: usize,
    /// Where data record 0 starts.
    pub data_start: usize,
    pub offsets: Vec<usize>,
}

/// What an edit cannot hide. `touch -r` restores the time of the last write,
/// but any write or rename moves the change time, and a copy is a new inode.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Stamp {
    pub ctime: u64,
    pub inode: u64,
}

/// Everything about the source that must still match.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Source {
    pub size: usize,
    pub mtime: u64,
    pub stamp: Stamp,
    /// FNV-1a of the first 4 KiB.
    pub hash: u64,
}

fn nanos(sec: i64, nsec: i64) -> u64 {
    match (u64::try_from(sec), u64::try_from(nsec)) {
        (Ok(s), Ok(n)) => s.saturating_mul(1_000_000_000).saturating_add(n),
        _ => 0,
    }
}

pub fn mtime(meta: &Metadata) -> u64 {
    nanos(meta.mtime(), meta.mtime_nsec())
}

pub fn source_stamp(file: &File) -> Option<Stamp> {
    let meta = file.metadata().ok()?;
    Some(Stamp {
        ctime: nanos(meta.ctime(), meta.ctime_nsec()),
        inode: meta.ino(),
    })
}

/// Whatever changes when a file is written.
pub fn stamp_of(meta: &Metadata) -> (u64, u64, u64) {
    (
        meta.len(),
        mtime(meta),
        nanos(meta.ctime(), meta.ctime_nsec()),
    )
}

pub fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn head_hash(host: &(impl Host + ?Sized), file: &File, size: usize) -> Option<u64> {
    let mut head = vec![0; size.min(SAMPLE)];
    let whole = read_exact_at(host, file, &mut head, 0).ok()?;
    whole.then(|| fnv1a(&head))
}

pub fn checksum(body: &[u8]) -> u64 {
    xxhash_rust::xxh64::xxh64(body, 0)
}

pub fn checkpoints_for(rows: usize, stride: usize) -> usize {
    rows.div_ceil(stride)
}

/// The length of an index file, if that many checkpoints are allowed.
pub fn encoded_bytes(checkpoints: usize) -> Option<usize> {
    (checkpoints <= MAX_CHECKPOINTS).then(|| MIN_BYTES + 8 * checkpoints)
}

fn too_large(name: &str, stride: usize) -> Fault {
    let limit =
        format!("index for {name} exceeds {MAX_BYTES} bytes ({MAX_CHECKPOINTS} checkpoints)");
    Fault::Usage(if stride < MAX_STRIDE {
        format!("{limit} at --stride {stride}; increase --stride (up to {MAX_STRIDE})")
    } else {
        format!("{limit} even at maximum --stride {MAX_STRIDE}")
    })
}

pub fn check_checkpoints(n: usize, name: &str, stride: usize) -> Res<()> {
    if n > MAX_CHECKPOINTS {
        Err(too_large(name, stride))
    } else {
        Ok(())
    }
}

/// Version, dialect, comment marker and flags.
fn dialect(o: &Opts) -> [u8; 8] {
    let flags = u8::from(o.comment.is_some())
        | u8::from(o.headers) << 1
        | u8::from(o.dialect.strict_quotes) << 2
        | u8::from(o.bom) << 3;
    let (delim, quote) = (o.dialect.delimiter, o.dialect.quote);
    [
        VERSION,
        delim,
        quote,
        o.comment.unwrap_or(0),
        flags,
        0,
        0,
        0,
    ]
}

fn encode(idx: &Index, o: &Opts, s: &Source) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(encoded_bytes(idx.offsets.len())?);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&dialect(o));
    let fields = [
        s.size as u64,
        s.mtime,
        idx.stride as u64,
        idx.rows as u64,
        idx.columns as u64,
        idx.bom as u64,
        idx.data_start as u64,
        s.hash,
        o.dialect.max_field_bytes as u64,
        s.stamp.ctime,
        s.stamp.inode,
    ];
    let offsets = idx.offsets.iter().map(|n| *n as u64);
    for v in fields.into_iter().chain(offsets) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let sum = checksum(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    Some(out)
}

/// `None` for anything stale, foreign or damaged.
pub fn decode(raw: &[u8], o: &Opts, s: &Source) -> Option<Index> {
    let (body, sum) = raw.split_last_chunk::<CHECKSUM>()?;
    let (head, rest) = body.split_first_chunk::<16>()?;
    if head[..8] != *MAGIC || head[8..] != dialect(o) {
        return None;
    }
    let (words, []) = rest.as_chunks::<8>() else {
        return None;
    };
    let word = |w: &[u8; 8]| u64::from_le_bytes(*w);
    let (fields, offsets) = words.split_first_chunk::<11>()?;
    let [
        size,
        mtime,
        stride,
        rows,
        columns,
        bom,
        data_start,
        hash,
        max_field,
        ctime,
        inode,
    ] = fields.each_ref().map(word);
    let found = Source {
        size: size as usize,
        mtime,
        stamp: Stamp { ctime, inode },
        hash,
    };
    let (stride, rows, data_start) = (stride as usize, rows as usize, data_start as usize);
    let ok = found == *s
        && (1..=o.dialect.max_field_bytes as u64).contains(&max_field)
        && (1..=MAX_STRIDE).contains(&stride)
        && (bom == 0 || bom == 3)
        && (bom as usize..=s.size).contains(&data_start)
        && encoded_bytes(checkpoints_for(rows, stride)) == Some(raw.len())
        && checksum(body) == word(sum);
    if !ok {
        return None;
    }
    let offsets: Vec<usize> = offsets.iter().map(|w| word(w) as usize).collect();
    let ok = offsets.first().is_none_or(|n| *n == data_start)
        && offsets.last().is_none_or(|n| *n < s.size)
        && offsets.is_sorted_by(|a, b| a < b);
    ok.then_some(Index {
        rows,
        columns: columns as usize,
        stride,
        bom: bom as usize,
        data_start,
        offsets,
    })
}

fn default_path(path: &Path) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(".idx");
    name.into()
}

/// The index next to `path`, if it can be trusted.
pub fn load(file: &File, path: &Path, o: &Opts, stamp: Stamp) -> Option<Index> {
    let meta = file.metadata().ok().filter(Metadata::is_file)?;
    let side = default_path(path);
    let fits = |m: &Metadata| m.is_file() && (MIN_BYTES..=MAX_BYTES).contains(&(m.len() as usize));
    // A symlink in its place is ignored, as upstream does.
    std::fs::symlink_metadata(&side).ok().filter(fits)?;
    let mut side = File::open(side).ok()?;
    let side_meta = side.metadata().ok().filter(fits)?;
    // A change in the same clock tick as the index write can leave every stamp
    // equal.
    if stamp.ctime >= mtime(&side_meta) {
        return None;
    }
    let mut raw = Vec::with_capacity(side_meta.len() as usize);
    side.read_to_end(&mut raw).ok()?;
    let size = meta.len() as usize;
    let source = Source {
        size,
        mtime: mtime(&meta),
        stamp,
        hash: head_hash(&crate::host::System, file, size)?,
    };
    decode(&raw, o, &source)
}

fn trusted(host: &dyn Host, file: &File, o: &Opts) -> Option<Index> {
    let Input::File(path) = &o.input else {
        return None;
    };
    load(file, path, o, host.stamp(file)?)
}

/// Answers `count` from an index. False if there is none.
pub fn count(host: &mut dyn Host, file: &File, o: &Opts) -> Res<bool> {
    let Some(idx) = trusted(host, file, o) else {
        return Ok(false);
    };
    out::write(host, format!("{}\t{}\n", idx.rows, idx.columns).as_bytes())?;
    Ok(true)
}

/// Feeds the next chunk of `file` below `end` to `reader`, and ends the input
/// there. Returns whether anything was read.
fn feed_chunk(
    host: &dyn Host,
    file: &File,
    end: usize,
    at: &mut usize,
    buf: &mut [u8],
    reader: &mut StreamReader,
) -> Res<bool> {
    let n = buf.len().min(end - *at);
    let got = match n {
        0 => 0,
        _ => retry(|| host.read_at(file, &mut buf[..n], *at)).map_err(io("<file>"))?,
    };
    if got > 0 {
        *at += got;
        reader.feed(&buf[..got]);
    }
    if got == 0 || *at >= end {
        reader.finish();
    }
    Ok(got > 0)
}

/// Answers `slice` by seeking to the checkpoint before it. False if there is
/// no index.
pub fn slice(host: &mut dyn Host, file: &File, o: &Opts) -> Res<bool> {
    let Some(idx) = trusted(host, file, o) else {
        return Ok(false);
    };
    let (opts, end) = (
        o.dialect,
        file.metadata().map_err(io("<file>"))?.len() as usize,
    );
    let mut out = Out::new(o.comment);
    let mut buf = vec![0; CHUNK];
    if o.headers && idx.data_start > idx.bom {
        let mut reader = StreamReader::with_capacity(opts, 4096.min(idx.data_start));
        let (mut at, mut spans) = (idx.bom, vec![]);
        loop {
            let more = at < idx.data_start;
            if !feed_chunk(host, file, idx.data_start, &mut at, &mut buf, &mut reader)? && more {
                return Ok(false);
            }
            if o.comment.is_some_and(|c| !reader.skip_comments(c)) {
                continue;
            }
            match reader.next_row(&mut spans)? {
                StreamStep::NeedMore => {}
                StreamStep::Eof => break,
                StreamStep::Row(_) => {
                    write_row(&mut out, reader.buffer(), &spans, &opts);
                    out.check(host)?;
                    break;
                }
            }
        }
    }
    let start = o.start.unwrap_or(0);
    let want = o
        .len
        .unwrap_or(usize::MAX)
        .min(idx.rows.saturating_sub(start));
    if want == 0 {
        out.flush(host)?;
        return Ok(true);
    }
    let skip = start % idx.stride;
    let mut sink = Slice::new(opts, skip, Some(want), out);
    let mut reader = StreamReader::with_capacity(opts, 4096);
    let mut at = idx.offsets[start / idx.stride];
    let mut len = 0;
    while !sink.is_over() {
        if at < end {
            let n = (end - at).min(CHUNK - len);
            let got = retry(|| host.read_at(file, &mut buf[len..len + n], at));
            let got = got.map_err(io("<file>"))?;
            if got == 0 {
                at = end;
            }
            at += got;
            len += got;
        }
        let eof = at >= end;
        let whole = eof || o.comment.is_some();
        let cut = if whole {
            len
        } else {
            csv::chunk_cut(&buf[..len])
        };
        let mut data = &buf[..cut];
        if let Some(marker) = o.comment {
            reader.feed(data);
            if eof {
                reader.finish();
            }
            while !sink.is_over() && reader.skip_comments(marker) {
                if !matches!(reader.scan_row(&mut sink)?, StreamStep::Row(_)) {
                    break;
                }
                sink.out.check(host)?;
            }
        } else {
            let lines = whole_lines(data, &opts);
            if reader.buffered_bytes() == 0
                && lines > 0
                && let Some((kind, rows)) = scan_lines(&data[..lines], opts.quote)
            {
                sink.lines(host, &data[..lines], kind, rows)?;
                data = &data[lines..];
            }
            if !sink.is_over() && !data.is_empty() {
                reader.feed_projected(data, &mut sink)?;
            }
            if !sink.is_over() && eof {
                reader.finish();
                reader.drain_sink(&mut sink)?;
            }
            sink.out.check(host)?;
        }
        if eof {
            break;
        }
        buf.copy_within(cut..len, 0);
        len -= cut;
    }
    sink.out.flush(host)?;
    Ok(true)
}

/// Finds checkpoints chunk by chunk, keeping only an incomplete record.
pub struct ChunkIndexer {
    o: Options,
    stride: usize,
    /// Records so far, including those before the first chunk.
    pub rows: usize,
    line: usize,
    pub offsets: Vec<usize>,
    carry: Vec<u8>,
    /// Where `carry` starts in the file.
    carry_at: usize,
}

impl ChunkIndexer {
    pub fn new(o: Options, stride: usize, rows: usize, line: usize) -> ChunkIndexer {
        ChunkIndexer {
            o,
            stride,
            rows,
            line,
            offsets: vec![],
            carry: vec![],
            carry_at: 0,
        }
    }

    fn scan(&mut self, data: &[u8], at: usize, eof: bool) -> csv::Result<usize> {
        let (o, line, offsets) = (&self.o, self.line, &mut self.offsets);
        let res =
            csv::index_rows_prefix(data, 0, line, o, eof, self.stride, self.rows, at, offsets)
                .map_err(|e| e.shifted(at))?;
        self.rows += res.rows;
        self.line = res.line;
        Ok(res.consumed)
    }

    /// Takes the chunk at `at`. `last` says that it need not end with a line.
    pub fn chunk(&mut self, data: &[u8], at: usize, last: bool, eof: bool) -> csv::Result<()> {
        if self.carry.is_empty() {
            let cut = if last {
                data.len()
            } else {
                csv::chunk_cut(data)
            };
            let used = self.scan(&data[..cut], at, eof)?;
            self.carry.extend_from_slice(&data[used..]);
            self.carry_at = at + used;
            return Ok(());
        }
        let mut carry = std::mem::take(&mut self.carry);
        carry.extend_from_slice(data);
        let used = self.scan(&carry, self.carry_at, eof)?;
        carry.drain(..used);
        self.carry = carry;
        self.carry_at += used;
        Ok(())
    }

    /// Completes the last record at the end of the file.
    pub fn finish(&mut self) -> csv::Result<()> {
        if !self.carry.is_empty() {
            let mut carry = std::mem::take(&mut self.carry);
            let used = self.scan(&carry, self.carry_at, true)?;
            carry.drain(..used);
            self.carry = carry;
        }
        Ok(())
    }

    pub fn is_done(&self) -> bool {
        self.carry.is_empty()
    }
}

/// The first record, and where the data starts.
#[derive(Default)]
struct First {
    columns: usize,
    data_start: usize,
    line: usize,
}

fn read_first(host: &dyn Host, file: &File, o: &Opts, bom: usize, size: usize) -> Res<First> {
    let mut reader = StreamReader::with_capacity(o.dialect, 4096);
    let (mut buf, mut at) = (vec![0; CHUNK], bom);
    let mut more =
        |reader: &mut StreamReader| feed_chunk(host, file, size, &mut at, &mut buf, reader);
    loop {
        more(&mut reader)?;
        if o.comment.is_some_and(|c| !reader.skip_comments(c)) {
            continue;
        }
        let here = |r: &StreamReader| (bom + r.consumed_bytes(), r.line());
        let mut start = here(&reader);
        let columns = match reader.scan_row(&mut NoopSink).map_err(|e| e.shifted(bom))? {
            StreamStep::NeedMore => continue,
            StreamStep::Eof => 0,
            StreamStep::Row(row) => {
                if o.headers {
                    // Comments behind the header are no data.
                    while o.comment.is_some_and(|c| !reader.skip_comments(c)) {
                        more(&mut reader)?;
                    }
                    start = here(&reader);
                }
                row.fields
            }
        };
        let (data_start, line) = start;
        return Ok(First {
            columns,
            data_start,
            line,
        });
    }
}

/// `index`: scans the whole file, then publishes the sidecar atomically.
pub fn build(host: &mut dyn Host, o: &Opts, path: &Path) -> Res<()> {
    debug_assert!(o.command == Command::Index);
    let name = shown(path);
    let file = host.open(path).map_err(io(&name))?;
    let meta = file.metadata().map_err(io(&name))?;
    if !meta.is_file() {
        return usage(format!("'index' requires a regular file: {name}"));
    }
    let size = meta.len() as usize;
    // An unknown stamp is written as zeros, which never match a file.
    let stamp = host.stamp(&file).unwrap_or_default();
    let Some(hash) = head_hash(host, &file, size) else {
        return usage(format!("failed to read header sample of {name}"));
    };
    let source = Source {
        size,
        mtime: mtime(&meta),
        stamp,
        hash,
    };
    let opts = o.dialect;
    let stride = o.stride.unwrap_or(DEFAULT_STRIDE);
    let mut head = vec![0; size.min(3)];
    read_exact_at(host, &file, &mut head, 0)?;
    let bom = if o.bom { csv::bom_len(&head) } else { 0 };
    let first = read_first(host, &file, o, bom, size)?;
    let from = first.data_start;
    let mut found = FoundRows::Fallback;
    if o.jobs > 1 && o.comment.is_none() && from < size {
        found = host.index_rows(&IndexJob {
            file: &file,
            opts: &opts,
            from,
            width: first.columns,
            jobs: o.jobs,
            stride,
        });
    }
    let (rows, offsets) = match found {
        FoundRows::Done { rows, offsets } => (rows, offsets),
        FoundRows::TooLarge => return Err(too_large(&name, stride)),
        FoundRows::Fallback if from >= size => (0, vec![]),
        FoundRows::Fallback => match o.comment {
            Some(marker) => scan_commented(host, &file, &opts, marker, &first, stride, &name)?,
            None => scan_serial(host, &file, &opts, &first, size, stride, &name)?,
        },
    };
    let after = file.metadata().map_err(io(&name))?;
    if stamp_of(&after) != stamp_of(&meta) || host.stamp(&file).unwrap_or_default() != stamp {
        return usage(format!(
            "{name} changed while it was being indexed; run hcsv index again"
        ));
    }
    check_checkpoints(checkpoints_for(rows, stride), &name, stride)?;
    let idx = Index {
        rows,
        columns: first.columns,
        stride,
        bom,
        data_start: from,
        offsets,
    };
    let target = o.output.clone().unwrap_or_else(|| default_path(path));
    let bytes = encode(&idx, o, &source).ok_or_else(|| too_large(&name, stride))?;
    publish(&target, &bytes).map_err(io(&target))
}

fn scan_serial(
    host: &dyn Host,
    file: &File,
    o: &Options,
    first: &First,
    size: usize,
    stride: usize,
    name: &str,
) -> Res<(usize, Vec<usize>)> {
    let mut indexer = ChunkIndexer::new(*o, stride, 0, first.line);
    let (mut at, mut buf) = (first.data_start, vec![0; CHUNK]);
    while at < size {
        let n = CHUNK.min(size - at);
        let got = retry(|| host.read_at(file, &mut buf[..n], at)).map_err(io(name))?;
        if got == 0 {
            break;
        }
        let eof = at + got >= size;
        indexer.chunk(&buf[..got], at, eof, eof)?;
        check_checkpoints(indexer.offsets.len(), name, stride)?;
        at += got;
    }
    indexer.finish()?;
    Ok((indexer.rows, indexer.offsets))
}

/// With comments, only the parser knows where a record starts.
fn scan_commented(
    host: &dyn Host,
    file: &File,
    o: &Options,
    marker: u8,
    first: &First,
    stride: usize,
    name: &str,
) -> Res<(usize, Vec<usize>)> {
    let mut reader = StreamReader::with_capacity(*o, 4096);
    let (mut at, mut buf) = (first.data_start, vec![0; CHUNK]);
    let size = file.metadata().map_err(io(name))?.len() as usize;
    let (mut rows, mut offsets) = (0, vec![]);
    while !reader.is_finished() {
        feed_chunk(host, file, size, &mut at, &mut buf, &mut reader)?;
        while reader.skip_comments(marker) {
            let start = first.data_start + reader.consumed_bytes();
            let step = reader.scan_row(&mut NoopSink);
            let step =
                step.map_err(|e| e.shifted(first.data_start).shifted_lines(first.line - 1))?;
            if !matches!(step, StreamStep::Row(_)) {
                break;
            }
            if rows % stride == 0 {
                check_checkpoints(offsets.len() + 1, name, stride)?;
                offsets.push(start);
            }
            rows += 1;
        }
    }
    Ok((rows, offsets))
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
