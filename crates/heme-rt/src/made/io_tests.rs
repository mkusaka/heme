//! Translated from `std.io_tests`.
pub use crate::made::io_tests_chunk_tape as chunk_tape;
pub use crate::made::types::*;
use crate::sys::*;
use crate::*;
use std::sync::{Arc, Mutex};

// std/io_tests.blood
#[cfg(test)]
/// Whether `data` read as a file yields exactly the lines `std.text.lines` reads from it.
#[cfg(test)]
pub(crate) fn file_matches_lines(
    data: &str,
) -> Result<bool, rt::OneOf3<IoError, Malformed, TooLong>> {
    let got: Vec<Str> = rt::io_tests::file_lines(data, rt::io::Options::default())?;
    Ok(rt::io_tests::same_lines(&got, &rt::text::lines(data)))
}

// std/io_tests.blood
#[cfg(test)]
/// The line endings a reader must agree with `std.text.lines` on, in one corpus: no line, a
/// whole line, a final newline, blank lines, `\r\n`, a bare `\r` at the end, a `\r` inside a
/// line, and two `\r` before the `\n`.
#[cfg(test)]
pub(crate) fn line_corpus() -> Vec<Str> {
    let out: Vec<Str> = vec![
        Str::new(),
        Str::lit("a"),
        Str::lit("a\n"),
        Str::lit("\n"),
        Str::lit("\n\n"),
        Str::lit("a\n\n"),
        Str::lit("a\r\n"),
        Str::lit("a\r\nb\r\n"),
        Str::lit("a\r"),
        Str::lit("a\rb\n"),
        Str::lit("a\r\r\n"),
    ];
    out
}

// std/io_tests.blood
#[cfg(test)]
/// Whether two line lists hold the same lines, byte for byte.
#[cfg(test)]
pub(crate) fn same_lines(got: &Vec<Str>, want: &Vec<Str>) -> bool {
    if got.len() != want.len() {
        return false;
    }
    for i in 0..got.len() as u64 {
        if got[i as usize] != want[i as usize] {
            return false;
        }
    }
    true
}

// std/io_tests.blood
#[cfg(test)]
/// The lines `std.io.StdinLineReader` reads with `opts`.
#[cfg(test)]
pub(crate) fn stdin_lines(
    opts: rt::io::Options,
) -> Result<Vec<Str>, rt::OneOf3<IoError, Malformed, TooLong>> {
    let mut r: StdinLineReader = rt::StdinLineReader::new(opts);
    rt::io_tests::stdin_rest_lines(&mut r)
}

// std/io_tests.blood
#[cfg(test)]
/// Standard input answered from [[std.io_tests.ChunkTape]], at most one chunk a read, so a test
/// can split a line at any byte boundary.
#[cfg(test)]
pub struct ChunkStdio;
#[cfg(test)]
impl ChunkStdio {
    pub fn provide() -> rt::service::Provided {
        STDIO.provide_fixed(&(&Self as &dyn Stdio))
    }
}
#[cfg(test)]
impl Stdio for ChunkStdio {
    fn read_in(&self, into: &mut Bytes) -> Result<u64, IoError> {
        Ok(rt::io_tests::chunk_tape::next(into))
    }
    fn write_out(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Ok(())
    }
    fn write_err_bytes(&self, bytes: &[u8]) -> Result<(), IoError> {
        let _ = bytes;
        Ok(())
    }
    fn eprintln(&self, s: &str) {
        let _ = s;
    }
    fn is_tty(&self, fd: i32) -> bool {
        let _ = fd;
        false
    }
}

// std/io_tests.blood
#[cfg(test)]
/// The state one `ChunkTape` answers from: one fresh, empty tape per `provide`.
#[cfg(test)]
pub struct ChunkTapeMem {
    state: std::sync::Arc<rt::sync::Mutex<ChunkState>>,
}
#[cfg(test)]
impl ChunkTapeMem {
    pub fn provide() -> rt::service::Provided {
        let state = std::sync::Arc::new(rt::sync::Mutex::new(ChunkState {
            data: Vec::new(),
            pos: 0,
            chunk: 1,
            reads: 0,
        }));
        let layer = std::sync::Arc::new(Self { state });
        CHUNK_TAPE.provide(layer)
    }
}
#[cfg(test)]
impl ChunkTape for ChunkTapeMem {
    fn feed(&self, bytes: &[u8]) {
        (|st: &mut ChunkState| st.data.extend_from_slice(bytes))(&mut *self.state.lock());
    }
    fn set_chunk(&self, n: u64) {
        (|st: &mut ChunkState| -> () {
            st.chunk = if n == 0 { 1 } else { n };
        })(&mut *self.state.lock());
    }
    fn reads(&self) -> u64 {
        (|st: &mut ChunkState| st.reads)(&mut *self.state.lock())
    }
    fn left(&self) -> u64 {
        (|st: &mut ChunkState| st.data.len() as u64 - st.pos)(&mut *self.state.lock())
    }
    fn next(&self, into: &mut Bytes) -> u64 {
        let mut got: Vec<u8> = Vec::new();
        (|st: &mut ChunkState| -> () {
            st.reads += 1;
            let room: u64 = st.data.len() as u64 - st.pos;
            let take: u64 = if room < st.chunk { room } else { st.chunk };
            got = st.data[st.pos as usize..(st.pos + take) as usize].to_vec();
            st.pos += take;
        })(&mut *self.state.lock());
        let n: u64 = got.len() as u64;
        rt::push_bytes(into, &got);
        n
    }
}

// std/io_tests.blood
#[cfg(test)]
/// Seeds the chunked standard input with `text`.
#[cfg(test)]
pub(crate) fn chunk_feed(text: &str) {
    let bytes: Vec<u8> = text.as_bytes().to_vec();
    rt::io_tests::chunk_tape::feed(&bytes);
}

// std/io_tests.blood
#[cfg(test)]
/// Every line still to come from `r` (stdin), as owned text. Needs only `std.sys.Stdio`.
#[cfg(test)]
pub(crate) fn stdin_rest_lines(
    r: &mut StdinLineReader,
) -> Result<Vec<Str>, rt::OneOf3<IoError, Malformed, TooLong>> {
    let mut out: Vec<Str> = Vec::new();
    loop {
        match r.next_line()? {
            Some(line) => {
                out.push(line);
                continue;
            }
            None => break,
        }
    }
    Ok(out)
}

// std/io_tests.blood
#[cfg(test)]
/// The bytes of an optional byte line, empty when it is absent.
#[cfg(test)]
pub(crate) fn bytes_of(o: &Option<Vec<u8>>) -> Vec<u8> {
    match o {
        Some(bytes) => rt::clone_vec(bytes),
        None => Vec::new(),
    }
}

// std/io_tests.blood
#[cfg(test)]
/// Whether an optional byte line is absent.
#[cfg(test)]
pub(crate) fn no_bytes(o: &Option<Vec<u8>>) -> bool {
    match o {
        Some(bytes) => {
            let _ = bytes;
            false
        }
        None => true,
    }
}

// std/io_tests.blood
#[cfg(test)]
/// The lines `std.io.FdLineReader` reads from a fresh in-memory file holding `data`.
#[cfg(test)]
pub(crate) fn file_lines(
    data: &str,
    opts: rt::io::Options,
) -> Result<Vec<Str>, rt::OneOf3<IoError, Malformed, TooLong>> {
    rt::sys::fs::write("/io-reader.txt", &data.as_bytes().to_vec()).map_err(rt::OneOf3::A)?;
    rt::io_tests::file_lines_at("/io-reader.txt", opts)
}

// std/io_tests.blood
#[cfg(test)]
/// Whether reading `data` as a file fails `TooLong` with `max`, and nothing else.
#[cfg(test)]
pub(crate) fn file_refuses_too_long(data: &str, max: u64) -> bool {
    match 'try_1: {
        let _ = match rt::io_tests::file_lines(data, rt::io::Options::bounded(max)) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf3::A(IoError { .. })) => false,
        Err(rt::OneOf3::B(Malformed { .. })) => false,
        Err(rt::OneOf3::C(TooLong { max: seen })) => seen == max,
    }
}

// std/io_tests.blood
#[cfg(test)]
/// Whether `r.next_line()` (fd) fails `TooLong` with `max`, and nothing else.
#[cfg(test)]
pub(crate) fn fd_next_line_refused(r: &mut FdLineReader, max: u64) -> bool {
    match 'try_1: {
        let _ = match r.next_line() {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf3::A(IoError { .. })) => false,
        Err(rt::OneOf3::B(Malformed { .. })) => false,
        Err(rt::OneOf3::C(TooLong { max: seen })) => seen == max,
    }
}

// std/io_tests.blood
#[cfg(test)]
/// Whether `r.next_line()` (stdin) fails `TooLong` with `max`, and nothing else.
#[cfg(test)]
pub(crate) fn stdin_next_line_refused(r: &mut StdinLineReader, max: u64) -> bool {
    match 'try_1: {
        let _ = match r.next_line() {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf3::A(IoError { .. })) => false,
        Err(rt::OneOf3::B(Malformed { .. })) => false,
        Err(rt::OneOf3::C(TooLong { max: seen })) => seen == max,
    }
}

// std/io_tests.blood
#[cfg(test)]
/// The lines `std.io.FdLineReader` reads from the file at `path`, owning and closing its fd.
#[cfg(test)]
pub(crate) fn file_lines_at(
    path: &str,
    opts: rt::io::Options,
) -> Result<Vec<Str>, rt::OneOf3<IoError, Malformed, TooLong>> {
    let fd: Fd = rt::sys::fs::open(path, OpenHow::Read).map_err(rt::OneOf3::A)?;
    let r: FdLineReader = rt::FdLineReader::new(fd, path, opts);
    let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
    let r = &mut *r_scope;
    rt::io_tests::fd_rest_lines(r)
}

// std/io_tests.blood
#[cfg(test)]
/// Whether `r` (fd) has no line left.
#[cfg(test)]
pub(crate) fn fd_no_line(
    r: &mut FdLineReader,
) -> Result<bool, rt::OneOf3<IoError, Malformed, TooLong>> {
    match r.next_line()? {
        Some(line) => {
            let _ = line;
            Ok(false)
        }
        None => Ok(true),
    }
}

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn fd_size_and_close(fd: Fd) -> Result<u64, IoError> {
    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
    rt::sys::fs::size(fd)
}

// std/io_tests.blood
#[cfg(test)]
/// Asserts one raw non-blocking read returned a line and hands back its bytes.
#[cfg(test)]
pub(crate) fn expect_nonblocking_line(o: LineRead) -> Vec<u8> {
    match o {
        LineRead::Line(bytes) => bytes,
        LineRead::NeedMore => {
            assert!(false);
            Vec::new()
        }
        LineRead::Eof => {
            assert!(false);
            Vec::new()
        }
    }
}

// std/io_tests.blood
#[cfg(test)]
/// Whether one raw non-blocking read returned exactly `want` as its line body.
#[cfg(test)]
pub(crate) fn line_is(o: &LineRead, want: &[u8]) -> bool {
    match o {
        LineRead::Line(bytes) => bytes == want,
        LineRead::NeedMore => false,
        LineRead::Eof => false,
    }
}

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn new_io_pipe() -> Result<PipePair, Errno> {
    let mut fds: PipePair = PipePair {
        read: -1,
        write: -1,
    };
    let _ = rt::raw::sys::io_test_pipe_sys::pipe(&mut fds)?;
    Ok(fds)
}

// std/io_tests.blood
#[cfg(test)]
/// Switches `fd` to non-blocking, closing it before returning an error if that fails.
#[cfg(test)]
pub(crate) fn nonblocking_fd(fd: Fd) -> Result<Fd, Errno> {
    let failed: Option<Errno> = match 'try_1: {
        match rt::os::set_nonblocking(fd) {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(None)
    } {
        Ok(v) => v,
        Err(e) => Some(e),
    };
    if let Some(e) = failed {
        rt::os::close_quiet(fd);
        return Err(e);
    }
    Ok(fd)
}

// std/io_tests.blood
#[cfg(test)]
/// Whether one raw non-blocking read answered `Eof`.
#[cfg(test)]
pub(crate) fn read_eof(o: &LineRead) -> bool {
    match o {
        LineRead::Eof => true,
        LineRead::NeedMore => false,
        LineRead::Line(bytes) => {
            let _ = bytes;
            false
        }
    }
}

// std/io_tests.blood
#[cfg(test)]
/// Whether one raw non-blocking read answered `NeedMore`.
#[cfg(test)]
pub(crate) fn read_need_more(o: &LineRead) -> bool {
    match o {
        LineRead::NeedMore => true,
        LineRead::Line(bytes) => {
            let _ = bytes;
            false
        }
        LineRead::Eof => false,
    }
}

// std/io_tests.blood
#[cfg(test)]
/// Whether `r.try_next_line_bytes()` fails `TooLong { max }` and nothing else.
#[cfg(test)]
pub(crate) fn fd_try_next_refused(r: &mut FdLineReader, max: u64) -> bool {
    match 'try_1: {
        let _ = match r.try_next_line_bytes() {
            Ok(v) => v,
            Err(e) => break 'try_1 Err(e),
        };
        Ok(false)
    } {
        Ok(v) => v,
        Err(rt::OneOf2::A(IoError { .. })) => false,
        Err(rt::OneOf2::B(TooLong { max: seen })) => seen == max,
    }
}

// std/io_tests.blood
#[cfg(test)]
/// Real nonblocking pipe in chunk-byte writes: NeedMore before close, then Eof (or TooLong if the
/// oracle saw an overlong line); compare bytes and line count.
#[cfg(test)]
pub(crate) fn seeded_pipe_matches(
    seed: u64,
    max: u64,
    chunk: u64,
) -> Result<bool, rt::OneOf2<Errno, IoError>> {
    let data: Bytes = rt::io_tests::seeded_stream(seed, max, chunk);
    let (want, want_long) = rt::io_tests::seeded_oracle(&data, max);
    let mut got: Vec<Vec<u8>> = Vec::new();
    let ends: PipePair = rt::io_tests::new_io_pipe().map_err(rt::OneOf2::A)?;
    let mut write_end: PipeEnd = PipeEnd::Open(ends.write);
    let end_1__ = 'defer_1: {
        let rfd: Fd = match rt::io_tests::nonblocking_fd(rt::os::from_raw(ends.read)) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)),
        };
        let r: FdLineReader =
            rt::FdLineReader::new(rfd, "seeded-pipe", rt::io::Options::bounded(max));
        let mut r_scope = Scoped::new(r, rt::FdLineReader::close_quiet);
        let r = &mut *r_scope;
        let mut long_before_close: bool = false;
        let mut at: u64 = 0;
        while at < data.len() as u64 && !long_before_close {
            let take: u64 = if data.len() as u64 - at < chunk {
                data.len() as u64 - at
            } else {
                chunk
            };
            match rt::os::write_raw_all(ends.write, &data[at as usize..(at + take) as usize]) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(rt::OneOf2::A(e)),
            };
            at += take;
            match match rt::io_tests::seeded_drain(r, &mut got) {
                Ok(v) => v,
                Err(e) => break 'defer_1 Err(rt::OneOf2::B(e)),
            } {
                SeededStop::NeedMore => {}
                SeededStop::Eof => break 'defer_1 Ok(false),
                SeededStop::TooLong => {
                    long_before_close = true;
                }
            }
        }
        rt::io_tests::seeded_close_write(&mut write_end);
        match match rt::io_tests::seeded_drain(r, &mut got) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(rt::OneOf2::B(e)),
        } {
            SeededStop::NeedMore => break 'defer_1 Ok(false),
            SeededStop::Eof => {
                if long_before_close || want_long {
                    break 'defer_1 Ok(false);
                }
            }
            SeededStop::TooLong => {
                if !want_long {
                    break 'defer_1 Ok(false);
                }
            }
        }
        if r.line() != got.len() as u64 + 1 {
            break 'defer_1 Ok(false);
        }
        Ok(rt::io_tests::same_byte_lines(&got, &want))
    };
    rt::io_tests::seeded_close_write(&mut write_end);
    end_1__
}

// std/io_tests.blood
#[cfg(test)]
/// Zero-alloc sans-I/O streaming hex decoder (`[u8]` -> `[u8]`): decodes pairs of ASCII hex
/// digits into bytes, reporting `DestinationTooSmall`, `NeedMoreInput` (odd trailing byte before
/// `Eof`), `InvalidInput` (non-hex byte or odd trailing byte at `Eof`), or `Done`.
#[cfg(test)]
pub(crate) fn hex_decode_step(src: &[u8], dst: &mut [u8], end: StreamEnd) -> TransformStep {
    let _budget = AllocBudget::new(0);
    let mut r: u64 = 0;
    let mut w: u64 = 0;
    while r < src.len() as u64 {
        if src.len() as u64 - r < 2 {
            return match end {
                StreamEnd::More => rt::TransformStep::need_more_input(r, w),
                StreamEnd::Eof => rt::TransformStep::invalid_input(r, w),
            };
        }
        if w >= dst.len() as u64 {
            return rt::TransformStep::destination_too_small(r, w);
        }
        let hi: u8 = match rt::enc::hex_nibble(src[r as usize]) {
            Some(v) => v,
            None => return rt::TransformStep::invalid_input(r, w),
        };
        let lo: u8 = match rt::enc::hex_nibble(src[(r + 1) as usize]) {
            Some(v) => v,
            None => return rt::TransformStep::invalid_input(r + 1, w),
        };
        dst[w as usize] = (hi << 4u8) | lo;
        r += 2;
        w += 1;
    }
    rt::TransformStep::done(r, w)
}

// std/io_tests.blood
#[cfg(test)]
/// Zero-alloc sans-I/O streaming hex encoder (`[u8]` -> `[u8]`): writes 2 ASCII hex bytes per
/// input byte and returns `DestinationTooSmall` whenever fewer than 2 bytes remain in `dst`.
#[cfg(test)]
pub(crate) fn hex_encode_step(src: &[u8], dst: &mut [u8]) -> TransformStep {
    let _budget = AllocBudget::new(0);
    let mut r: u64 = 0;
    let mut w: u64 = 0;
    while r < src.len() as u64 {
        if dst.len() as u64 - w < 2 {
            return rt::TransformStep::destination_too_small(r, w);
        }
        let b: u8 = src[r as usize];
        dst[w as usize] = rt::io_tests::HEX_DIGITS[(b >> 4u8) as u64 as usize];
        dst[(w + 1) as usize] = rt::io_tests::HEX_DIGITS[(b & 15) as u64 as usize];
        r += 1;
        w += 2;
    }
    rt::TransformStep::done(r, w)
}

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn step_is_done_zero_alloc(step: TransformStep) -> bool {
    let _budget = AllocBudget::new(0);
    step.is_done()
}

// std/io_tests.blood
#[cfg(test)]
/// Drives `hex_encode_step` -> `hex_decode_step` over arbitrary input chunk size and tiny fixed
/// stack destination buffers with strictly zero heap allocations.
#[cfg(test)]
pub(crate) fn stream_hex_roundtrip(
    input: &[u8],
    enc_scratch: &mut [u8],
    dec_scratch: &mut [u8],
    chunk_size: u64,
    dst_cap: u64,
) -> bool {
    let _budget = AllocBudget::new(0);
    let mut encoded: [u8; 64] = [0u8; 64];
    let mut enc_len: u64 = 0;
    let mut in_off: u64 = 0;
    while in_off < input.len() as u64 {
        let mut take: u64 = chunk_size;
        if input.len() as u64 - in_off < take {
            take = input.len() as u64 - in_off;
        }
        let chunk = &input[in_off as usize..(in_off + take) as usize];
        let mut c_off: u64 = 0;
        while c_off < chunk.len() as u64 {
            let step: TransformStep = rt::io_tests::hex_encode_step(
                &chunk[c_off as usize..chunk.len()],
                &mut enc_scratch[..dst_cap as usize],
            );
            for i in 0..step.written {
                encoded[(enc_len + i) as usize] = enc_scratch[i as usize];
            }
            enc_len += step.written;
            c_off += step.read;
            match step.status {
                TransformStatus::Done => {}
                TransformStatus::DestinationTooSmall => {
                    if step.written == 0 && dst_cap >= 2 {
                        return false;
                    }
                }
                TransformStatus::NeedMoreInput => return false,
                TransformStatus::InvalidInput => return false,
            }
        }
        in_off += take;
    }
    if enc_len != input.len() as u64 * 2 {
        return false;
    }
    // Stream-decode back through a tiny carry buffer + tiny dst slice, exercising NeedMoreInput and
    // DestinationTooSmall across every chunk boundary.
    // Stream-decode back through a tiny carry buffer + tiny dst slice, exercising NeedMoreInput and
    // DestinationTooSmall across every chunk boundary.
    let mut decoded: [u8; 32] = [0u8; 32];
    let mut dec_len: u64 = 0;
    let mut carry: [u8; 32] = [0u8; 32];
    let mut carry_len: u64 = 0;
    let mut e_off: u64 = 0;
    while e_off < enc_len || carry_len > 0 {
        let mut take: u64 = chunk_size;
        if enc_len - e_off < take {
            take = enc_len - e_off;
        }
        if 32 - carry_len < take {
            take = 32 - carry_len;
        }
        for i in 0..take {
            carry[(carry_len + i) as usize] = encoded[(e_off + i) as usize];
        }
        carry_len += take;
        e_off += take;
        let end: StreamEnd = if e_off >= enc_len {
            StreamEnd::Eof
        } else {
            StreamEnd::More
        };
        let mut consumed: u64 = 0;
        loop {
            let step: TransformStep = rt::io_tests::hex_decode_step(
                &carry[consumed as usize..carry_len as usize],
                &mut dec_scratch[..dst_cap as usize],
                end,
            );
            for i in 0..step.written {
                decoded[(dec_len + i) as usize] = dec_scratch[i as usize];
            }
            dec_len += step.written;
            consumed += step.read;
            match step.status {
                TransformStatus::Done => break,
                TransformStatus::NeedMoreInput => break,
                TransformStatus::DestinationTooSmall => {
                    if step.written == 0 {
                        return false;
                    }
                    continue;
                }
                TransformStatus::InvalidInput => return false,
            }
        }
        let rem: u64 = carry_len - consumed;
        for i in 0..rem {
            carry[i as usize] = carry[(consumed + i) as usize];
        }
        carry_len = rem;
    }
    if dec_len != input.len() as u64 {
        return false;
    }
    for i in 0..input.len() as u64 {
        if decoded[i as usize] != input[i as usize] {
            return false;
        }
    }
    true
}

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn assert_stdout_chunks(got: &Vec<Bytes>, want: &[Str]) {
    assert_eq!(got.len() as u64, want.len() as u64);
    for i in 0..want.len() as u64 {
        assert!(&got[i as usize] == want[i as usize].as_bytes());
    }
}

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn check_stdout_pipe() -> Result<bool, Errno> {
    let ends = rt::io_tests::new_io_pipe()?;
    let reader = rt::os::from_raw(ends.read);
    let _reader_guard = Scoped::new(reader, rt::os::close_quiet);
    let end_1__ = 'defer_1: {
        let _ = match rt::raw::test::trap_child::dup2(ends.write, 1) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(e),
        };
        match rt::os::fcntl_nonblocking(1, true) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(e),
        };
        let size: u64 = 2_097_152;
        let mut w = rt::StdoutWriter::new();
        let result = w.write_with(|buf| buf.resize(size as usize, b'x'));
        let sent = match rt::os::bytes_readable(reader) {
            Ok(v) => v,
            Err(e) => break 'defer_1 Err(e),
        };
        Ok(
            matches!(&result, Err(e) if matches!(e.kind, IoKind::WouldBlock) && e.path == "<stdout>" && sent > 0 && sent < size && w.len() == size - sent),
        )
    };
    rt::sys::close_raw(ends.write);
    end_1__
}

// std/io_tests.blood
#[cfg(test)]
/// The control and read side of one chunked standard input: the bytes a test seeds, handed out
/// `chunk` bytes at a time, with the number of reads and the bytes still to come.
#[cfg(test)]
pub trait ChunkTape: Send + Sync {
    /// Appends `bytes` to the input a later read hands out.
    fn feed(&self, bytes: &[u8]) {
        rt::service::undefined("std.io_tests.ChunkTape.feed")
    }
    /// Makes every later read hand out at most `n` bytes (`0` means `1`).
    fn set_chunk(&self, n: u64) {
        rt::service::undefined("std.io_tests.ChunkTape.set_chunk")
    }
    /// How many reads have happened.
    fn reads(&self) -> u64 {
        rt::service::undefined("std.io_tests.ChunkTape.reads")
    }
    /// How many seeded bytes are still to be read.
    fn left(&self) -> u64 {
        rt::service::undefined("std.io_tests.ChunkTape.left")
    }
    /// Hands the next chunk to `into`: how many bytes landed, `0` at the end of input.
    fn next(&self, into: &mut Bytes) -> u64 {
        rt::service::undefined("std.io_tests.ChunkTape.next")
    }
}
#[cfg(test)]
pub static CHUNK_TAPE: rt::service::Service<dyn ChunkTape> = rt::service::Service::new();

// std/io_tests.blood
#[cfg(test)]
/// Every line still to come from `r` (file descriptor), as owned text. Needs only `std.sys.Fs`.
#[cfg(test)]
pub(crate) fn fd_rest_lines(
    r: &mut FdLineReader,
) -> Result<Vec<Str>, rt::OneOf3<IoError, Malformed, TooLong>> {
    let mut out: Vec<Str> = Vec::new();
    loop {
        match r.next_line()? {
            Some(line) => {
                out.push(line);
                continue;
            }
            None => break,
        }
    }
    Ok(out)
}

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub(crate) fn same_byte_lines(got: &Vec<Vec<u8>>, want: &Vec<Vec<u8>>) -> bool {
    if got.len() != want.len() {
        return false;
    }
    for i in 0..got.len() as u64 {
        if !(&got[i as usize] == &want[i as usize]) {
            return false;
        }
    }
    true
}

// std/io_tests.blood
#[cfg(test)]
/// Closes a pipe write end once, marking it Closed so deferred cleanup cannot close it twice.
#[cfg(test)]
pub(crate) fn seeded_close_write(end: &mut PipeEnd) {
    let open: PipeEnd = *end;
    *end = PipeEnd::Closed;
    match open {
        PipeEnd::Open(raw) => rt::sys::close_raw(raw),
        PipeEnd::Closed => {}
    }
}

// std/io_tests.blood
#[cfg(test)]
/// Drains ready lines until NeedMore, Eof, or TooLong; unexpected I/O failures propagate.
#[cfg(test)]
pub(crate) fn seeded_drain(
    r: &mut FdLineReader,
    got: &mut Vec<Vec<u8>>,
) -> Result<SeededStop, IoError> {
    Ok(
        match 'try_1: {
            Ok(loop {
                match match r.try_next_line_bytes() {
                    Ok(v) => v,
                    Err(e) => break 'try_1 Err(e),
                } {
                    LineRead::Line(bytes) => {
                        got.push(bytes);
                        continue;
                    }
                    LineRead::NeedMore => break SeededStop::NeedMore,
                    LineRead::Eof => break SeededStop::Eof,
                }
            })
        } {
            Ok(v) => v,
            Err(rt::OneOf2::B(TooLong { .. })) => SeededStop::TooLong,
            Err(rt::OneOf2::A(e)) => return Err(e),
        },
    )
}

// std/io_tests.blood
#[cfg(test)]
/// Byte oracle: lines before the first one over max, and whether that line exists.
#[cfg(test)]
pub(crate) fn seeded_oracle(data: &[u8], max: u64) -> (Vec<Vec<u8>>, bool) {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut at: u64 = 0;
    while at < data.len() as u64 {
        let nl: u64 = rt::bytes::find_byte(data, at, data.len() as u64, b'\n');
        let end: u64 = if nl > at && data[(nl - 1) as usize] == b'\r' {
            nl - 1
        } else {
            nl
        };
        if end - at > max {
            return (out, true);
        }
        out.push((&data[at as usize..end as usize]).to_vec());
        at = if nl < data.len() as u64 {
            nl + 1
        } else {
            data.len() as u64
        };
    }
    (out, false)
}

// std/io_tests.blood
#[cfg(test)]
/// Seeded stream from a, b, CR, LF, é, CRLF; empty lines split an exact-max CR from its LF.
#[cfg(test)]
pub(crate) fn seeded_stream(seed: u64, max: u64, chunk: u64) -> Bytes {
    let mut data: Bytes = Bytes::new();
    let tokens: [Str; 6] = [
        Str::lit("a"),
        Str::lit("b"),
        Str::lit("\r"),
        Str::lit("\n"),
        Str::lit("é"),
        Str::lit("\r\n"),
    ];
    let pad: u64 = (chunk - ((max + 1) % chunk)) % chunk;
    for _ in 0..pad {
        rt::push_byte(&mut data, b'\n');
    }
    for _ in 0..max {
        rt::push_byte(&mut data, b'a');
    }
    rt::push_bytes(&mut data, "\r\n".as_bytes());
    let mut rng: Rng = rt::rand::seeded(seed.wrapping_add(max * 131));
    for _ in 0..(1 + rng.below(24)) {
        rt::push_bytes(&mut data, tokens[rng.below(6) as usize].as_bytes());
    }
    data
}

// std/io_tests.blood
#[cfg(test)]
#[cfg(test)]
pub const HEX_DIGITS: [u8; 16] = [
    b'0', b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b'a', b'b', b'c', b'd', b'e', b'f',
];
