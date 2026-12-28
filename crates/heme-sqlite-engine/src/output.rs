use crate::*;

/// No descriptor that can reach the caller enters the query engine. A batch
/// owns its TSV until the last statement and snapshot check both succeed.
#[derive(Debug)]
pub struct Output {
    pub destination: Destination,
    pub cells: Vec<OwnedVal>,
    pub returning: Spool,
    pub buf: Bytes,
    pub scratch: String,
    pub spill: Option<Spill>,
    // File offset corresponding to buf[0]. The buffer contains:
    // [0..sent) already on disk, [sent..sealed) ready to write,
    // [sealed..len) the growing block.
    pub spilled: u64,
    pub sent: u64,
    pub sealed: u64,
    pub last_size: u64,
    pub repeats: Vec<RepeatSpan>,
}

#[derive(Clone, Copy, Debug)]
pub struct Spill {
    pub reader: i32,
    pub writer: i32,
}

/// Compare adjacent blocks at the same granularity as the first spill.
pub const FLUSH_AT: u64 = 65_536;

/// Coalesce distinct blocks for disk I/O. Replay reuses this same allocation.
pub const SPILL_BATCH: u64 = 16 * FLUSH_AT;

impl Output {
    pub fn memory() -> Output {
        Output {
            buf: Bytes::new(),
            destination: Destination::Tsv,
            cells: Vec::new(),
            returning: spool_new(),
            scratch: String::new(),
            spill: None,
            spilled: 0,
            sent: 0,
            sealed: 0,
            last_size: 0,
            repeats: Vec::new(),
        }
    }
}

impl Output {
    /// A script's answer: memory until it passes FLUSH_AT, then an unlinked file under
    /// `scratch` (`""`: memory only, bounded by MAX_RETAINED). Nothing touches `scratch`
    /// before the first spill.
    pub fn staged(scratch: &str) -> Output {
        Output {
            buf: Bytes::with_capacity(4096),
            scratch: scratch.to_string(),
            destination: Destination::Tsv,
            cells: Vec::new(),
            returning: spool_new(),
            spill: None,
            spilled: 0,
            sent: 0,
            sealed: 0,
            last_size: 0,
            repeats: Vec::new(),
        }
    }
}

impl Spill {
    // CreateNew is write-only. Open a verified sibling for playback, then
    // unlink before writing any result. A crash cannot leave query data behind.
    pub fn open(dir: &str) -> Result<Spill, Error> {
        let (pid, seed) = fs::temp_seed("bsqlite");
        for i in 0u64..64 {
            let name = fs::temp_name(dir, "bsqlite", pid, seed.wrapping_add(i));
            let w = match fs::open_mode_os(&name, OpenHow::CreateNew, 384) {
                Ok(v) => v,
                Err(e) => {
                    if matches!(e.kind, IoKind::Exists) {
                        continue;
                    }
                    return Err(io_to_err(&e));
                }
            };
            let result: Result<_, Error> = (|| {
                let created = match verify_locked_path(&name, w, LinkPolicy::AllowAliases) {
                    Ok(v) => v,
                    Err(e) => {
                        let made = fs::stat_fd(w).map_err(|_| e)?;
                        cleanup_created_file(&name, Some(made), LinkPolicy::AllowAliases);
                        return Err(e);
                    }
                };
                let r = match fs::open(&name, OpenHow::Read) {
                    Ok(v) => v,
                    Err(e) => {
                        cleanup_created_file(&name, Some(created), LinkPolicy::AllowAliases);
                        return Err(io_to_err(&e));
                    }
                };
                let result: Result<_, Error> = (|| {
                    let reader = match verify_locked_path(&name, r, LinkPolicy::AllowAliases) {
                        Ok(v) => v,
                        Err(e) => {
                            cleanup_created_file(&name, Some(created), LinkPolicy::AllowAliases);
                            return Err(e);
                        }
                    };
                    if !same_regular_file(created, reader) {
                        cleanup_created_file(&name, Some(created), LinkPolicy::AllowAliases);
                        return Err(Error::Io);
                    }
                    fs::remove(&name).map_err(|e| io_to_err(&e))?;
                    Ok(Spill {
                        reader: r.raw,
                        writer: w.raw,
                    })
                })();
                if result.is_err() {
                    close_quiet(r);
                }
                result
            })();
            if result.is_err() {
                close_quiet(w);
            }
            return result;
        }
        Err(Error::Io)
    }
}

impl Output {
    /// Close a private spill once; clearing the slot makes a sibling release a no-op.
    pub fn release(&mut self) {
        let Some(file) = self.spill else {
            return;
        };
        self.spill = None;
        close_quiet(Fd { raw: file.writer });
        close_quiet(Fd { raw: file.reader });
    }
}

pub fn write_sink(sink: i32, bytes: &[u8]) -> Result<(), Error> {
    let fd = Fd { raw: sink };
    if let Err(e) = fs::write_all(fd, bytes) {
        if matches!(e.kind, IoKind::BrokenPipe) {
            return Err(Error::BrokenPipe);
        }
        return Err(io_to_err(&e));
    };
    Ok(())
}

// Repeat spans refer to offsets in the private spill stream. Only adjacent,
// exactly equal blocks qualify. Bound the directory independently of stream
// length: once full, subsequent distinct runs just spill as usual.
#[derive(Clone, Copy, Debug)]
pub struct RepeatSpan {
    pub start: u64,
    pub len: u64,
    pub extra: u64,
}

/// One step of a spill replay: the bytes read at this stream offset and how
/// many times they recur adjacently, so a repeat span stands for its copies.
#[derive(Clone, Copy, Debug)]
pub struct ReplayStep {
    pub len: u64,
    pub copies: u64,
}

impl Output {
    #[inline]
    pub fn block_size(&self) -> u64 {
        self.buf.len() as u64 - self.sealed
    }
}

impl Output {
    /// The only statement of how a spill stream is walked: consecutive equal
    /// blocks collapse into one read with more copies.
    pub fn replay_step(&self, size: u64, at: u64, k: u64) -> ReplayStep {
        let n = (size - at).min(SPILL_BATCH);
        if k < self.repeats.len() as u64 {
            let r = self.repeats[k as usize];
            if r.start == at {
                return ReplayStep {
                    len: r.len,
                    copies: 1 + r.extra,
                };
            }
            return ReplayStep {
                len: n.min(r.start - at),
                copies: 1,
            };
        }
        ReplayStep { len: n, copies: 1 }
    }
}

impl Output {
    /// Surface scratch failures before a later statement can commit. Keep
    /// the bytes in place so adjacent blocks still compare across statements.
    pub fn flush_ready(&mut self) -> Result<(), Error> {
        if self.sent == self.sealed {
            return Ok(());
        }
        let Some(file) = self.spill else {
            return Err(Error::Io);
        };
        write_sink(
            file.writer,
            &self.buf[self.sent as usize..self.sealed as usize],
        )?;
        self.sent = self.sealed;
        Ok(())
    }
}

impl Output {
    pub fn drain(&mut self) -> Result<(), Error> {
        self.flush_ready()?;
        self.spilled += self.sealed;
        self.buf.drain(..self.sealed as usize);
        self.sent = 0;
        self.sealed = 0;
        self.last_size = 0;
        Ok(())
    }
}

impl Output {
    pub fn seal_block(&mut self) -> Result<(), Error> {
        let n = self.block_size();
        if n == 0 {
            return Ok(());
        }
        let end = self.sealed;
        if n == self.last_size
            && self.buf[end as usize..(end + n) as usize]
                == self.buf[(end - n) as usize..end as usize]
        {
            let start = self.spilled + end - n;
            let k = self.repeats.len() as u64;
            if k > 0 && self.repeats[(k - 1) as usize].start == start {
                self.repeats[(k - 1) as usize].extra += 1;
                self.buf.truncate(end as usize);
                return Ok(());
            }
            if k < 128 {
                self.repeats.push(RepeatSpan {
                    start,
                    len: n,
                    extra: 1,
                });
                self.buf.truncate(end as usize);
                return Ok(());
            }
        }
        // Retire only the prefix before this block, so the next block
        // always has its predecessor in the same allocation.
        if self.buf.len() as u64 > SPILL_BATCH - FLUSH_AT {
            self.drain()?;
        }
        self.last_size = n;
        self.sealed = self.buf.len() as u64;
        Ok(())
    }
}

impl Output {
    pub fn open_spill(&mut self) -> Result<(), Error> {
        if self.spill.is_some() {
            return Ok(());
        }
        self.spill = Some(Spill::open(&self.scratch)?);
        if (self.buf.len() as u64) < SPILL_BATCH {
            self.buf.make_room(SPILL_BATCH - self.buf.len() as u64);
        };
        Ok(())
    }
}

impl Output {
    pub fn ensure_room(&mut self, len: u64) -> Result<(), Error> {
        if self.block_size() + len <= FLUSH_AT {
            return Ok(());
        }
        if self.scratch.is_empty() {
            if self.buf.len() as u64 + len > MAX_RETAINED {
                return Err(Error::ResourceLimit);
            }
            return Ok(());
        }
        self.open_spill()?;
        self.seal_block()
    }
}

impl Output {
    // A number's formatters append straight into `out.buf` (at most 32 bytes). Settle it
    // afterwards against its exact length: a number that ends within FLUSH_AT stays in place,
    // so an answer of at most FLUSH_AT bytes never spills. One that crosses the boundary is
    // lifted out and re-appended through `put_bytes`, which seals the block first. The
    // memory-only path charges actual bytes.
    #[inline]
    pub fn settle_number(&mut self, start: u64) -> Result<(), Error> {
        if matches!(self.destination, Destination::Discard) {
            self.buf.truncate(start as usize);
            return Ok(());
        }
        if self.block_size() <= FLUSH_AT || self.scratch.is_empty() {
            return Ok(());
        }
        let mut digits = Bytes::with_capacity(32);
        digits.push_bytes(&self.buf[start as usize..]);
        self.buf.truncate(start as usize);
        put_bytes(self, &digits)
    }
}

pub fn put_bytes(out: &mut Output, bytes: &[u8]) -> Result<(), Error> {
    if matches!(out.destination, Destination::Discard) {
        return Ok(());
    }
    out.ensure_room(bytes.len() as u64)?;
    if bytes.len() as u64 >= FLUSH_AT
        && let Some(file) = out.spill
    {
        out.drain()?;
        write_sink(file.writer, bytes)?;
        out.spilled += bytes.len() as u64;
        Ok(())
    } else {
        out.buf.push_bytes(bytes);
        Ok(())
    }
}

/// Append a staged statement's logical bytes in order, expanding any
/// repeated spill blocks, then release the source's scratch descriptors.
pub fn append_from(dst: &mut Output, src: &mut Output) -> Result<(), Error> {
    let result: Result<_, Error> = (|| {
        if src.spill.is_none() {
            if !src.buf.is_empty() {
                put_bytes(dst, &src.buf)?;
            }
            return Ok(());
        }
        src.drain()?;
        let Some(file) = src.spill else {
            return Err(Error::Corrupt);
        };
        let reader = Fd { raw: file.reader };
        let size = src.spilled;
        let mut at: u64 = 0;
        let mut k: u64 = 0;
        let mut block = Bytes::new();
        while at < size {
            let step = src.replay_step(size, at, k);
            read_exact(reader, at, step.len, &mut block)?;
            for _ in 0..step.copies {
                put_bytes(dst, &block)?;
            }
            if step.copies > 1 {
                k += 1;
            }
            at += step.len;
        }
        if !src.buf.is_empty() {
            put_bytes(dst, &src.buf)?;
        };
        Ok(())
    })();
    src.release();
    result
}

/// Logical bytes a staged statement will append: its spilled stream with
/// every adjacent repeat expanded, plus the unsealed tail still in memory.
pub fn staged_bytes(src: &Output) -> u64 {
    let mut total = src.spilled;
    for &r in src.repeats.iter() {
        total += r.len * r.extra;
    }
    total + src.buf.len() as u64
}

/// Prove, before the statement commits, that `append_from` cannot refuse.
/// A memory `Output` fails here while the statement still owns its mark, so
/// no row persists and no byte reaches the caller. A spilled one opens its
/// private file now, so no spill-open failure lands after commit either.
pub fn reserve_append(dst: &mut Output, src: &Output) -> Result<(), Error> {
    let staged = staged_bytes(src);
    if staged == 0 {
        return Ok(());
    }
    if dst.scratch.is_empty() {
        let room: u64 = MAX_RETAINED - (dst.buf.len() as u64).min(MAX_RETAINED);
        if staged > room {
            return Err(Error::ResourceLimit);
        }
        return Ok(());
    }
    if dst.spill.is_some() {
        return Ok(());
    }
    let over_flush = src.spill.is_some()
        || dst.buf.len() as u64 > FLUSH_AT
        || staged > FLUSH_AT - dst.buf.len() as u64;
    if over_flush {
        dst.open_spill()?;
    };
    Ok(())
}

pub fn put_byte(out: &mut Output, b: u8) -> Result<(), Error> {
    if matches!(out.destination, Destination::Discard) {
        return Ok(());
    }
    if out.block_size() >= FLUSH_AT {
        out.ensure_room(1)?;
    }
    out.buf.push_byte(b);
    Ok(())
}

impl Output {
    /// Expand an exact repeat by doubling `out.buf` only up to the replay buffer's limit,
    /// so a long run costs one write per batch, not per block. Answers how many copies one
    /// write carries and the block length.
    pub fn prepare_run(&mut self, copies: u64) -> (u64, u64) {
        let n = self.buf.len() as u64;
        if copies == 1 {
            return (1, n);
        }
        let run = copies.min(SPILL_BATCH / n);
        let bytes = run * n;
        self.buf.resize(bytes as usize, 0);
        let mut filled = n;
        while filled < bytes {
            let take = filled.min(bytes - filled);
            copy_within(&mut self.buf, filled, 0, take);
            filled += take;
        }
        (run, n)
    }
}

impl Output {
    pub fn write_run(&mut self, fd: i32, copies: u64) -> Result<(), Error> {
        let (run, n) = self.prepare_run(copies);
        let mut left = copies;
        while left > 0 {
            let take = left.min(run);
            write_sink(fd, &self.buf[..(take * n) as usize])?;
            left -= take;
        }
        Ok(())
    }
}

impl Output {
    pub fn write_run_stdio(&mut self, copies: u64) -> Result<(), Error> {
        let (run, n) = self.prepare_run(copies);
        let mut left = copies;
        while left > 0 {
            let take = left.min(run);
            write_stdio(&self.buf[..(take * n) as usize])?;
            left -= take;
        }
        Ok(())
    }
}

/// Standard output as a sink: a hung-up reader is `BrokenPipe`, a full disk
/// or quota is `Full`, any other failure `Io`.
pub fn write_stdio(bytes: &[u8]) -> Result<(), Error> {
    if let Err(e) = fs::write_out(bytes) {
        if matches!(e.kind, IoKind::BrokenPipe) {
            return Err(Error::BrokenPipe);
        }
        return Err(io_to_err(&e));
    };
    Ok(())
}

/// Where playback stands in a sealed spill stream: its size, the next offset, and the
/// next repeat span.
#[derive(Clone, Copy, Debug)]
pub struct SpillCursor {
    pub size: u64,
    pub at: u64,
    pub k: u64,
}

impl Output {
    /// Prepare a spilled answer for playback. Drain while the spill still owns both ends (a
    /// failure there leaves them to `release`), keep just the unsealed tail (at most FLUSH_AT
    /// bytes), then surface a delayed close failure and reject a short spill before the first
    /// byte escapes. From here on the caller owns `file.reader`; a failure here closes it.
    pub fn seal_spill(&mut self, file: Spill) -> Result<Bytes, Error> {
        self.drain()?;
        let mut tail = Bytes::with_capacity(self.buf.len());
        tail.push_bytes(&self.buf);
        self.spill = None;
        let result: Result<_, Error> = (|| {
            fs::close(Fd { raw: file.writer }).map_err(|e| io_to_err(&e))?;
            let reader = Fd { raw: file.reader };
            let st = fs::stat_fd(reader).map_err(|e| io_to_err(&e))?;
            if !matches!(st.kind, FileKind::File) || st.len != self.spilled {
                return Err(Error::Io);
            }
            Ok(tail)
        })();
        if result.is_err() {
            close_quiet(Fd { raw: file.reader });
        }
        result
    }
}

impl Output {
    /// Read the next run of a sealed spill into `out.buf`: how many adjacent copies to write,
    /// `0` once the stream is done. The one playback walk both `publish` forms share.
    pub fn next_run(&mut self, reader: Fd, cur: &mut SpillCursor) -> Result<u64, Error> {
        if cur.at >= cur.size {
            return Ok(0);
        }
        let step = self.replay_step(cur.size, cur.at, cur.k);
        read_exact(reader, cur.at, step.len, &mut self.buf)?;
        if step.copies > 1 {
            cur.k += 1;
        }
        cur.at += step.len;
        Ok(step.copies)
    }
}

impl Output {
    /// The sole hand-off to a borrowed descriptor. Keep the pager pinned
    /// through playback. Nothing after this point can fail SQL execution.
    pub fn publish(&mut self, fd: i32) -> Result<(), Error> {
        if let Some(file) = self.spill {
            let tail = self.seal_spill(file)?;
            let reader = Fd { raw: file.reader };
            let _reader_guard = Scoped::new(reader, close_quiet);
            let mut cur = SpillCursor {
                size: self.spilled,
                at: 0,
                k: 0,
            };
            let mut copies = self.next_run(reader, &mut cur)?;
            while copies > 0 {
                self.write_run(fd, copies)?;
                copies = self.next_run(reader, &mut cur)?;
            }
            if !tail.is_empty() {
                write_sink(fd, &tail)?;
            }
            return Ok(());
        }
        if !self.buf.is_empty() {
            write_sink(fd, &self.buf)?;
        };
        Ok(())
    }
}

impl Output {
    /// `publish` to standard output instead of a borrowed descriptor, with the same playback.
    /// An answer that never spilled goes from memory to `std.sys.Stdio` with no disk write.
    pub fn publish_stdio(&mut self) -> Result<(), Error> {
        if let Some(file) = self.spill {
            let tail = self.seal_spill(file)?;
            let reader = Fd { raw: file.reader };
            let _reader_guard = Scoped::new(reader, close_quiet);
            let mut cur = SpillCursor {
                size: self.spilled,
                at: 0,
                k: 0,
            };
            let mut copies = self.next_run(reader, &mut cur)?;
            while copies > 0 {
                self.write_run_stdio(copies)?;
                copies = self.next_run(reader, &mut cur)?;
            }
            if !tail.is_empty() {
                write_stdio(&tail)?;
            }
            return Ok(());
        }
        if !self.buf.is_empty() {
            write_stdio(&self.buf)?;
        };
        Ok(())
    }
}
