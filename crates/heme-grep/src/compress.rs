//! `std.compress` with `usize` lengths, until heme-grep uses `u64` as the converter does now.
pub mod gzip {
    pub use c::gzip::Error;
    use heme_compress as c;
    pub struct Options {
        pub max_out: usize,
    }
    #[derive(Debug)]
    pub struct Decoder(c::gzip::Decoder);
    impl Decoder {
        pub fn with_options(o: Options) -> Self {
            Self(c::gzip::Decoder::with_options(c::gzip::Options {
                max_out: o.max_out as u64,
            }))
        }
        pub fn is_finished(&self) -> bool {
            self.0.is_finished()
        }
        #[cfg(test)]
        pub fn staged_input(&self) -> usize {
            self.0.staged_input() as usize
        }
        pub fn push_bounded(
            &mut self,
            chunk: &[u8],
            max: usize,
            out: &mut Vec<u8>,
        ) -> Result<(usize, usize), Error> {
            self.0
                .push_bounded(chunk, max as u64, out)
                .map(|(a, b)| (a as usize, b as usize))
        }
        pub fn finish_bounded(&mut self, max: usize, out: &mut Vec<u8>) -> Result<usize, Error> {
            self.0.finish_bounded(max as u64, out).map(|n| n as usize)
        }
    }
    #[cfg(test)]
    pub fn decompress(b: &[u8], max: usize) -> Result<Vec<u8>, Error> {
        c::gzip::decompress(b, max as u64)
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
    pub use c::zstd::Error;
    use heme_compress as c;
    #[allow(dead_code)]
    pub const DEFAULT_MAX_OUT: usize = c::zstd::DEFAULT_MAX_OUT as usize;
    pub struct DecodeOptions {
        pub max_out: usize,
        pub max_window: usize,
    }
    pub struct Decoder(c::zstd::Decoder);
    impl Default for Decoder {
        fn default() -> Self {
            Self::new()
        }
    }
    impl Decoder {
        pub fn new() -> Self {
            Self(c::zstd::Decoder::new())
        }
        pub fn with_options(o: DecodeOptions) -> Self {
            Self(c::zstd::Decoder::with_options(c::zstd::DecodeOptions {
                max_out: o.max_out as u64,
                max_window: o.max_window as u64,
                reject_large_window: false,
            }))
        }
        pub fn push_bounded(
            &mut self,
            chunk: &[u8],
            max: usize,
            out: &mut Vec<u8>,
        ) -> Result<(usize, usize), Error> {
            self.0
                .push_bounded(chunk, max as u64, out)
                .map(|(a, b)| (a as usize, b as usize))
        }
        pub fn finish(self, out: &mut Vec<u8>) -> Result<usize, Error> {
            self.0.finish(out).map(|n| n as usize)
        }
    }
    #[cfg(test)]
    pub fn decompress(b: &[u8], max: usize) -> Result<Vec<u8>, Error> {
        c::zstd::decompress(b, max as u64)
    }
    #[cfg(test)]
    pub fn compress(input: &[u8]) -> Vec<u8> {
        use ruzstd::encoding::{CompressionLevel, compress_to_vec};
        compress_to_vec(input, CompressionLevel::Fastest)
    }
}
