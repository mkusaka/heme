//! Blood's `std.compress` decoders, which take compressed bytes in pieces, on top of `flate2` and
//! `ruzstd`.

/// Most of a push fails only after what was already decoded has been handed out.
macro_rules! errors {
    ($($name:ident),*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[allow(dead_code, reason = "some only happen with options that bgrep never sets")]
        pub enum Error { $($name),* }
    };
}

/// The compressed bytes a decoder holds and has not used.
#[derive(Debug, Default)]
struct Feed {
    bytes: Vec<u8>,
    at: usize,
}
impl Feed {
    fn push(&mut self, chunk: &[u8]) {
        self.bytes.drain(..self.at);
        self.at = 0;
        self.bytes.extend_from_slice(chunk);
    }
    fn rest(&self) -> &[u8] {
        &self.bytes[self.at..]
    }
}

pub mod gzip {
    use super::Feed;
    use flate2::{Crc, Decompress, FlushDecompress, Status};
    errors!(
        BadMagic,
        Corrupt,
        Truncated,
        ChecksumMismatch,
        OutputTooLarge
    );

    #[derive(Clone, Copy, Debug)]
    pub struct Options {
        pub max_out: usize,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Phase {
        Header,
        Body,
        Trailer,
    }

    /// Decodes concatenated gzip members and accepts zero padding after the last one.
    #[derive(Debug)]
    pub struct Decoder {
        opts: Options,
        phase: Phase,
        feed: Feed,
        inflate: Decompress,
        crc: Crc,
        seen_any: bool,
        finished: bool,
        total: usize,
        failed: Option<Error>,
    }

    impl Decoder {
        pub fn with_options(opts: Options) -> Decoder {
            Decoder {
                opts,
                phase: Phase::Header,
                feed: Feed::default(),
                inflate: Decompress::new(false),
                crc: Crc::new(),
                seen_any: false,
                finished: false,
                total: 0,
                failed: None,
            }
        }
        pub fn is_finished(&self) -> bool {
            self.finished
        }
        /// Compressed bytes held and not decoded yet.
        #[cfg(test)]
        pub fn staged_input(&self) -> usize {
            self.feed.rest().len()
        }
        /// Takes `chunk` and appends at most `max_step` decoded bytes to `out`. Returns how much of
        /// the chunk was used and how much was decoded.
        pub fn push_bounded(
            &mut self,
            chunk: &[u8],
            max_step: usize,
            out: &mut Vec<u8>,
        ) -> Result<(usize, usize), Error> {
            self.feed.push(chunk);
            Ok((chunk.len(), self.run(max_step, out)?))
        }
        /// Decodes what is held after the last chunk; the stream must end cleanly.
        pub fn finish_bounded(
            &mut self,
            max_step: usize,
            out: &mut Vec<u8>,
        ) -> Result<usize, Error> {
            let made = self.run(max_step, out)?;
            if made == 0 && !self.finished {
                if self.phase != Phase::Header || !self.seen_any || !self.feed.rest().is_empty() {
                    return Err(Error::Truncated);
                }
                self.finished = true;
            }
            Ok(made)
        }

        fn run(&mut self, max_step: usize, out: &mut Vec<u8>) -> Result<usize, Error> {
            if let Some(e) = self.failed.take() {
                return Err(e);
            }
            loop {
                match self.phase {
                    Phase::Header => {
                        if self.seen_any {
                            let zeros = self.feed.rest().iter().take_while(|b| **b == 0).count();
                            self.feed.at += zeros;
                        }
                        let Some(len) = header_len(self.feed.rest())? else {
                            return Ok(0);
                        };
                        self.feed.at += len;
                        self.inflate.reset(false);
                        self.crc.reset();
                        self.seen_any = true;
                        self.phase = Phase::Body;
                    }
                    Phase::Body => {
                        let (from, before) = (self.inflate.total_in(), self.inflate.total_out());
                        let start = out.len();
                        out.resize(start + max_step, 0);
                        let status = self.inflate.decompress(
                            self.feed.rest(),
                            &mut out[start..],
                            FlushDecompress::None,
                        );
                        let made = (self.inflate.total_out() - before) as usize;
                        out.truncate(start + made);
                        self.feed.at += (self.inflate.total_in() - from) as usize;
                        self.crc.update(&out[start..]);
                        self.total += made;
                        if self.total > self.opts.max_out {
                            out.truncate(start);
                            return Err(Error::OutputTooLarge);
                        }
                        match status {
                            Err(_) if made > 0 => self.failed = Some(Error::Corrupt),
                            Err(_) => return Err(Error::Corrupt),
                            Ok(Status::StreamEnd) => self.phase = Phase::Trailer,
                            Ok(_) => {}
                        }
                        if made > 0 || self.phase == Phase::Body {
                            return Ok(made);
                        }
                    }
                    Phase::Trailer => {
                        let Some(t) = self.feed.rest().first_chunk::<8>() else {
                            return Ok(0);
                        };
                        let word = |i| u32::from_le_bytes([t[i], t[i + 1], t[i + 2], t[i + 3]]);
                        if word(0) != self.crc.sum() || word(4) != self.crc.amount() {
                            return Err(Error::ChecksumMismatch);
                        }
                        self.feed.at += 8;
                        self.phase = Phase::Header;
                    }
                }
            }
        }
    }

    /// The length of the member header at the start of `b`, or nothing while it is incomplete.
    fn header_len(b: &[u8]) -> Result<Option<usize>, Error> {
        let at = |i: usize| b.get(i).copied();
        if at(0).is_some_and(|c| c != 0x1F) || at(1).is_some_and(|c| c != 0x8B) {
            return Err(Error::BadMagic);
        }
        if at(2).is_some_and(|c| c != 8) || at(3).is_some_and(|c| c & 0xE0 != 0) {
            return Err(Error::Corrupt);
        }
        if b.len() < 10 {
            return Ok(None);
        }
        let flags = b[3];
        let mut n = 10;
        if flags & 4 != 0 {
            let Some(len) = b[n..].first_chunk::<2>() else {
                return Ok(None);
            };
            n += 2 + usize::from(u16::from_le_bytes(*len));
        }
        for text in [8, 16] {
            if flags & text != 0 {
                let Some(end) = b.get(n..).and_then(|t| t.iter().position(|c| *c == 0)) else {
                    return Ok(None);
                };
                n += end + 1;
            }
        }
        if flags & 2 != 0 {
            let Some(want) = b.get(n..).and_then(|t| t.first_chunk::<2>()) else {
                return Ok(None);
            };
            let mut crc = Crc::new();
            crc.update(&b[..n]);
            if u16::from_le_bytes(*want) != crc.sum() as u16 {
                return Err(Error::ChecksumMismatch);
            }
            n += 2;
        }
        Ok((n <= b.len()).then_some(n))
    }

    #[cfg(test)]
    pub fn decompress(input: &[u8], max_out: usize) -> Result<Vec<u8>, Error> {
        let mut d = Decoder::with_options(Options { max_out });
        let mut out = vec![];
        let mut chunk = input;
        while d.push_bounded(chunk, 65_536, &mut out)?.1 > 0 {
            chunk = &[];
        }
        while d.finish_bounded(65_536, &mut out)? > 0 {}
        Ok(out)
    }

    #[cfg(test)]
    pub fn compress(input: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut e = flate2::write::GzEncoder::new(vec![], flate2::Compression::default());
        e.write_all(input).unwrap();
        e.finish().unwrap()
    }
}

pub mod zstd {
    use super::Feed;
    use ruzstd::decoding::FrameDecoder;
    use std::io::Read;
    errors!(
        BadMagic,
        Corrupt,
        OutputTooLarge,
        UnsupportedDict,
        DictMismatch,
        WindowTooLarge,
        ChecksumMismatch,
        Truncated
    );
    pub const DEFAULT_MAX_OUT: usize = 67_108_864;

    #[derive(Clone, Copy, Debug)]
    pub struct DecodeOptions {
        pub max_out: usize,
        pub max_window: usize,
    }
    impl Default for DecodeOptions {
        fn default() -> DecodeOptions {
            DecodeOptions {
                max_out: DEFAULT_MAX_OUT,
                max_window: 8 << 20,
            }
        }
    }

    enum Phase {
        Magic,
        Skip(usize),
        /// Inside a frame; the flag says whether a checksum follows its last block.
        Blocks(Box<FrameDecoder>, bool),
        /// Every block of the frame is decoded, and its last window is still to be handed out.
        Drain(Box<FrameDecoder>),
    }

    impl Default for Decoder {
        fn default() -> Decoder {
            Decoder::new()
        }
    }

    /// Decodes concatenated zstd frames and skips skippable ones.
    pub struct Decoder {
        opts: DecodeOptions,
        phase: Phase,
        feed: Feed,
        seen_any: bool,
        total: usize,
    }

    impl Decoder {
        pub fn new() -> Decoder {
            Decoder::with_options(DecodeOptions::default())
        }
        pub fn with_options(opts: DecodeOptions) -> Decoder {
            Decoder {
                opts,
                phase: Phase::Magic,
                feed: Feed::default(),
                seen_any: false,
                total: 0,
            }
        }
        /// Takes `chunk` and appends at most `max_step` decoded bytes to `out`. Returns how much of
        /// the chunk was used and how much was decoded.
        pub fn push_bounded(
            &mut self,
            chunk: &[u8],
            max_step: usize,
            out: &mut Vec<u8>,
        ) -> Result<(usize, usize), Error> {
            self.feed.push(chunk);
            Ok((chunk.len(), self.run(max_step, out)?))
        }
        /// Appends what is left after the last chunk; the stream must end cleanly.
        pub fn finish(mut self, out: &mut Vec<u8>) -> Result<usize, Error> {
            while self.run(65_536, out)? > 0 {}
            match self.phase {
                Phase::Magic if self.seen_any && self.feed.rest().is_empty() => Ok(self.total),
                _ => Err(Error::Truncated),
            }
        }

        fn run(&mut self, max_step: usize, out: &mut Vec<u8>) -> Result<usize, Error> {
            loop {
                let rest = &self.feed.bytes[self.feed.at..];
                match &mut self.phase {
                    Phase::Magic => {
                        let Some(magic) = rest.first_chunk::<4>() else {
                            return Ok(0);
                        };
                        if magic[0] & 0xF0 == 0x50 && magic[1..] == [0x2A, 0x4D, 0x18] {
                            let Some(len) = rest[4..].first_chunk::<4>() else {
                                return Ok(0);
                            };
                            self.phase = Phase::Skip(u32::from_le_bytes(*len) as usize);
                            self.feed.at += 8;
                            continue;
                        }
                        if *magic != [0x28, 0xB5, 0x2F, 0xFD] {
                            return Err(Error::BadMagic);
                        }
                        let Some(desc) = rest.get(4) else {
                            return Ok(0);
                        };
                        let Some(header) = rest.get(..4 + header_len(*desc)?) else {
                            return Ok(0);
                        };
                        let mut frame = Box::new(FrameDecoder::new());
                        frame.init(header).map_err(|_| Error::Corrupt)?;
                        self.feed.at += header.len();
                        self.phase = Phase::Blocks(frame, desc & 4 != 0);
                    }
                    Phase::Skip(left) => {
                        let n = rest.len().min(*left);
                        self.feed.at += n;
                        *left -= n;
                        if *left > 0 {
                            return Ok(0);
                        }
                        self.seen_any = true;
                        self.phase = Phase::Magic;
                    }
                    Phase::Blocks(frame, checksum) => {
                        let start = out.len();
                        let made = read(frame, max_step, out);
                        if made > 0 {
                            return self.count(made, start, out);
                        }
                        // One block at a time, so that a tiny block that decodes to a lot cannot
                        // pile up decoded bytes.
                        let Some(b) = rest.first_chunk::<3>() else {
                            return Ok(0);
                        };
                        let bits = u32::from_le_bytes([b[0], b[1], b[2], 0]);
                        let (last, kind, size) = (bits & 1 != 0, bits >> 1 & 3, bits >> 3);
                        let body = if kind == 1 { 1 } else { size as usize };
                        if kind == 3 || size > 128 << 10 {
                            return Err(Error::Corrupt);
                        }
                        let need = 3 + body + if last && *checksum { 4 } else { 0 };
                        let Some(block) = rest.get(..need) else {
                            return Ok(0);
                        };
                        frame
                            .decode_from_to(block, &mut [])
                            .map_err(|_| Error::Corrupt)?;
                        self.feed.at += need;
                        if last {
                            let Phase::Blocks(frame, _) =
                                std::mem::replace(&mut self.phase, Phase::Magic)
                            else {
                                unreachable!()
                            };
                            self.phase = Phase::Drain(frame);
                        }
                    }
                    Phase::Drain(frame) => {
                        let start = out.len();
                        let made = read(frame, max_step, out);
                        if made > 0 {
                            return self.count(made, start, out);
                        }
                        if let Some(want) = frame.get_checksum_from_data()
                            && frame.get_calculated_checksum() != Some(want)
                        {
                            return Err(Error::ChecksumMismatch);
                        }
                        self.seen_any = true;
                        self.phase = Phase::Magic;
                    }
                }
            }
        }

        fn count(&mut self, made: usize, start: usize, out: &mut Vec<u8>) -> Result<usize, Error> {
            self.total += made;
            if self.total > self.opts.max_out {
                out.truncate(start);
                return Err(Error::OutputTooLarge);
            }
            Ok(made)
        }
    }

    fn read(frame: &mut FrameDecoder, max: usize, out: &mut Vec<u8>) -> usize {
        let (start, n) = (out.len(), frame.can_collect().min(max));
        out.resize(start + n, 0);
        let got = frame.read(&mut out[start..]).unwrap_or(0);
        out.truncate(start + got);
        got
    }

    /// The bytes of a frame header after its magic number.
    fn header_len(desc: u8) -> Result<usize, Error> {
        if desc & 8 != 0 {
            return Err(Error::Corrupt);
        }
        let single = desc & 32 != 0;
        let size = match desc >> 6 {
            0 => usize::from(single),
            k => 1 << k,
        };
        Ok(1 + usize::from(!single) + [0, 1, 2, 4][usize::from(desc & 3)] + size)
    }

    #[cfg(test)]
    pub fn decompress(input: &[u8], max_out: usize) -> Result<Vec<u8>, Error> {
        let mut d = Decoder::with_options(DecodeOptions {
            max_out,
            ..DecodeOptions::default()
        });
        let mut out = vec![];
        let mut chunk = input;
        while d.push_bounded(chunk, 65_536, &mut out)?.1 > 0 {
            chunk = &[];
        }
        d.finish(&mut out)?;
        Ok(out)
    }

    #[cfg(test)]
    pub fn compress(input: &[u8]) -> Vec<u8> {
        use ruzstd::encoding::{CompressionLevel, compress_to_vec};
        compress_to_vec(input, CompressionLevel::Fastest)
    }
}
