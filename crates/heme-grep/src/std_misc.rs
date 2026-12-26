//! Small functions of Blood's standard library, each under the module it has there.

pub mod bytes {
    pub use heme_regex::Malformed;
    pub fn count_byte(d: &[u8], c: u8) -> usize {
        memchr::memchr_iter(c, d).count()
    }
    pub fn starts_with(d: &[u8], prefix: &[u8]) -> bool {
        d.starts_with(prefix)
    }
    pub fn eq_ignore_ascii_case(bytes: &[u8], from: usize, to: usize, lit: &str) -> bool {
        bytes[from..to].eq_ignore_ascii_case(lit.as_bytes())
    }
    pub fn validate_utf8(bytes: &[u8]) -> Result<(), Malformed> {
        match std::str::from_utf8(bytes) {
            Ok(_) => Ok(()),
            Err(e) => Err(Malformed {
                at: e.valid_up_to(),
            }),
        }
    }
    /// The scalar at `i` and its length.
    pub fn decode_utf8_at(bytes: &[u8], i: usize) -> Result<crate::text::Decoded, Malformed> {
        let len = heme_regex::utf8_step(bytes, i)?;
        let s = std::str::from_utf8(&bytes[i..i + len]).map_err(|_| Malformed { at: i })?;
        let c = s.chars().next().ok_or(Malformed { at: i })?;
        Ok(crate::text::Decoded { c: c as u32, len })
    }
}

pub mod text {
    use crate::bytes::Malformed;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Decoded {
        pub c: u32,
        pub len: usize,
    }
    pub fn ascii_lower_str(s: &str) -> String {
        s.to_ascii_lowercase()
    }
    pub fn ascii_upper(b: u8) -> u8 {
        b.to_ascii_uppercase()
    }
    pub fn concat(a: &str, b: &str) -> String {
        [a, b].concat()
    }
    pub fn contains(s: &str, needle: &str) -> bool {
        s.contains(needle)
    }
    pub fn count(s: &str, needle: &str) -> usize {
        s.matches(needle).count()
    }
    pub fn find(s: &str, needle: &str) -> Result<usize, crate::NotFound> {
        s.find(needle).ok_or(crate::NotFound)
    }
    pub fn starts_with(s: &str, prefix: &str) -> bool {
        s.starts_with(prefix)
    }
    #[cfg(test)]
    pub fn lines(s: &str) -> Vec<String> {
        s.lines().map(str::to_string).collect()
    }
    pub fn split(s: &str, sep: &str) -> Vec<String> {
        s.split(sep).map(str::to_string).collect()
    }
    pub fn from_utf8_slice(bytes: &[u8]) -> Result<String, Malformed> {
        heme_regex::to_str(bytes)
    }
    /// Simple upper case: a scalar whose upper case is one scalar maps to it.
    pub fn upper_char(c: u32) -> u32 {
        let Some(ch) = char::from_u32(c) else {
            return c;
        };
        let mut up = ch.to_uppercase();
        match (up.next(), up.next()) {
            (Some(u), None) => u as u32,
            _ => c,
        }
    }
    /// The simple case folding of `c`, or `c` when it has none.
    pub fn fold_char(c: u32) -> u32 {
        use heme_regex::{Fold, simple_folds};
        static FOLDS: std::sync::LazyLock<Vec<Fold>> = std::sync::LazyLock::new(simple_folds);
        if c < 128 {
            return u32::from((c as u8).to_ascii_lowercase());
        }
        match FOLDS.binary_search_by_key(&(c as usize), |f| f.plain) {
            Ok(i) => FOLDS[i].folded as u32,
            Err(_) => c,
        }
    }
    pub fn push_u64(s: &mut String, x: usize) {
        use std::fmt::Write;
        // Writing to a string cannot fail.
        let _ = write!(s, "{x}");
    }
}

pub mod enc {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Base64 {
        Standard,
    }
    pub fn push_base64(s: &mut String, bytes: &[u8], len: usize, _alphabet: Base64) {
        const DIGITS: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        for c in bytes[..len].chunks(3) {
            let word = |i: usize| u32::from(c.get(i).copied().unwrap_or(0));
            let bits = word(0) << 16 | word(1) << 8 | word(2);
            for k in 0..4 {
                s.push(if k > c.len() {
                    '='
                } else {
                    DIGITS[(bits >> (18 - 6 * k) & 63) as usize] as char
                });
            }
        }
    }
}

pub mod hash {
    #[cfg(test)]
    pub fn crc32(d: &[u8]) -> u32 {
        let mut crc = flate2::Crc::new();
        crc.update(d);
        crc.sum()
    }
    pub fn xxh64(data: &[u8], seed: usize) -> usize {
        xxhash_rust::xxh64::xxh64(data, seed as u64) as usize
    }
}

pub mod mem {
    pub use std::mem::{replace, swap};
}

pub mod perf {
    use std::sync::OnceLock;
    use std::time::Instant;
    #[cfg(test)]
    pub fn thread_id() -> usize {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        std::thread::current().id().hash(&mut h);
        h.finish() as usize >> 1
    }
    /// Nanoseconds of a clock that only moves forward.
    pub fn now_ns() -> usize {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed().as_nanos() as usize + 1
    }
}

pub mod time {
    pub use std::time::Duration;
    pub fn nanos(ns: usize) -> Duration {
        Duration::from_nanos(ns as u64)
    }
    /// Nanoseconds since 1970.
    pub fn wall_ns() -> i64 {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        since.map_or(0, |d| d.as_nanos() as i64)
    }
}

pub mod json {
    use heme_regex::U8x32;

    fn needs_escape(b: u8) -> bool {
        b < 32 || b == b'"' || b == b'\\'
    }
    #[cfg(test)]
    pub use serde_json::{Error as Bad, Value};
    #[cfg(test)]
    pub fn decode(s: &str) -> Result<Value, Bad> {
        serde_json::from_str(s)
    }
    /// The first byte at or after `from` that a JSON string must escape, or the length.
    pub fn find_escape(bytes: &[u8], from: usize) -> usize {
        let mut at = from.min(bytes.len());
        while at + 32 <= bytes.len() {
            let x = U8x32::load(bytes, at);
            let m = (x.lt(32) | x.eq(b'"') | x.eq(b'\\')).bitmask();
            if m != 0 {
                return at + m.trailing_zeros() as usize;
            }
            at += 32;
        }
        let rest = bytes[at..].iter().position(|b| needs_escape(*b));
        rest.map_or(bytes.len(), |i| at + i)
    }
    /// Appends the escape sequence of `c`, or `c` itself when it needs none.
    pub fn push_escape_byte(out: &mut Vec<u8>, c: u8) {
        let short = match c {
            8 => b'b',
            9 => b't',
            10 => b'n',
            12 => b'f',
            13 => b'r',
            b'"' | b'\\' => c,
            0..32 => {
                out.extend_from_slice(b"\\u00");
                out.push(b'0' | c >> 4);
                out.push(b"0123456789abcdef"[usize::from(c & 15)]);
                return;
            }
            _ => {
                out.push(c);
                return;
            }
        };
        out.extend_from_slice(&[b'\\', short]);
    }
    /// Appends UTF-8 `bytes` as a JSON string.
    pub fn push_str_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
        out.push(b'"');
        let mut from = 0;
        loop {
            let to = find_escape(bytes, from);
            out.extend_from_slice(&bytes[from..to]);
            let Some(c) = bytes.get(to) else {
                break;
            };
            push_escape_byte(out, *c);
            from = to + 1;
        }
        out.push(b'"');
    }
}

pub mod io {
    /// How much output is collected before it is written.
    pub const STDOUT_BUFFER_BYTES: usize = 65_536;
}

/// Appends the decimal form of `x`.
pub fn push_u64(out: &mut Vec<u8>, x: usize) {
    let mut buf = [0; 20];
    let (mut at, mut x) = (buf.len(), x);
    loop {
        at -= 1;
        buf[at] = b'0' + (x % 10) as u8;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    out.extend_from_slice(&buf[at..]);
}

/// The capacity Blood's `Bytes` takes to hold `want` bytes: exactly that, but at least 64, for an
/// empty buffer, and doublings of the present capacity for any other. Rust would take exactly
/// `want` where one doubling is too little, and then double again for the next byte.
pub fn grow_cap(cap: usize, want: usize) -> usize {
    if cap == 0 {
        return want.max(64);
    }
    let mut c = cap.saturating_mul(2);
    while c < want {
        c = c.saturating_mul(2);
    }
    c
}
/// Blood's `Bytes.reserve`: room for `spare` bytes past the end.
#[inline]
pub fn reserve(b: &mut Vec<u8>, spare: usize) {
    let want = b.len() + spare;
    if want > b.capacity() {
        b.reserve_exact(grow_cap(b.capacity(), want) - b.len());
    }
}
/// Makes room for `spare` bytes of a line that has no end yet, when `rest` bytes of the file are
/// left. A line of more than 2 MiB moves to a block for all of them, whose unread part takes no
/// memory, where Blood copies the line at every doubling.
pub fn reserve_rest(b: &mut Vec<u8>, spare: usize, rest: usize) {
    if b.capacity() - b.len() < spare
        && (b.len() <= 2 << 20 || rest <= spare || b.try_reserve_exact(rest).is_err())
    {
        reserve(b, spare);
    }
}
/// Makes room for a record of `n` bytes in a buffer that gets one record after another. It starts
/// with 64 bytes and doubles, as Blood's `Bytes` does, so that its blocks have the sizes that
/// others freed. A vector that starts with the length of its first piece never has those.
#[inline]
pub fn reserve_record(b: &mut Vec<u8>, n: usize) {
    if b.capacity() == 0 {
        b.reserve_exact(64);
    }
    reserve(b, n);
}

#[cfg(test)]
pub mod test {
    use crate::os::{self, Fd};
    use crate::sys::{Fs, IoError, OpenHow};

    /// A new directory that goes away with its value.
    #[derive(Debug)]
    pub struct TempDir(tempfile::TempDir);
    impl TempDir {
        pub fn with_prefix(prefix: &str) -> Result<TempDir, IoError> {
            // The system's own directory is a symbolic link on macOS, and `/tmp` is short.
            let d = tempfile::Builder::new().prefix(prefix).tempdir_in("/tmp");
            d.map(TempDir)
                .map_err(|_| crate::sys::io(crate::sys::IoKind::Denied, prefix))
        }
        pub fn path(&self) -> String {
            self.0.path().to_str().unwrap().to_string()
        }
        pub fn close_quiet(self) {}
    }
    /// A new empty file.
    #[derive(Debug)]
    pub struct TempFile {
        fd: Fd,
        path: String,
    }
    impl TempFile {
        pub fn create(prefix: &str) -> Result<TempFile, IoError> {
            let dir = os::temp_dir("/tmp", prefix).unwrap();
            let path = format!("{dir}.file");
            os::remove_all(&dir).unwrap();
            Ok(TempFile {
                fd: Fs::open(&path, OpenHow::CreateNew)?,
                path,
            })
        }
        pub fn path(&self) -> String {
            self.path.clone()
        }
        pub fn write_all(&self, bytes: &[u8]) -> Result<(), IoError> {
            Fs::write_all(&self.fd, bytes)
        }
        pub fn remove(self) {
            os::unlink_quiet(&self.path);
        }
        pub fn close(self) -> Result<(), IoError> {
            drop(self.fd);
            Ok(())
        }
    }
    pub fn make_dir_link(link: &str, target: &str) -> Result<(), IoError> {
        std::os::unix::fs::symlink(target, link)
            .map_err(|_| crate::sys::io(crate::sys::IoKind::Denied, link))
    }
    /// Whether the link could be made, which is always so outside Windows.
    pub fn try_make_file_link(link: &str, target: &str) -> Result<bool, IoError> {
        make_dir_link(link, target)?;
        Ok(true)
    }
}
