//! `apps/bwc/count.blood`.
use crate::*;

/// The bytes one streaming read asks for: small enough to stay out of RSS, large enough that
/// syscalls vanish under the scan.
pub const READ_CHUNK: u64 = 262144;

/// Thresholds for parallel positioned-read (`read_at`, never `mmap`) striping on non-Windows
/// regular files whose `fstat` size holds (see `count_stripe` and `count_stripes`):
/// - `STRIPE_MIN`: minimum file size (8 MiB) to amortize worker startup.
/// - `MAX_STRIPES`: upper bound on concurrent stripes (further clamped by `Tasks.width()`).
/// - `STRIPE_CHUNK`: per-stripe `read_at` buffer size (512 KiB).
/// - `NL_PROBE_MAX`: maximum forward scan (256 KiB) per newline stripe cut.
pub const STRIPE_MIN: u64 = 8_388_608;

pub const MAX_STRIPES: u64 = 4;

pub const STRIPE_CHUNK: u64 = 524_288;

pub const NL_PROBE_MAX: u64 = 262_144;

/// How `wc` turns bytes into characters: `LC_ALL=C`/`POSIX` counts one byte a character, and
/// every other locale decodes UTF-8.
#[derive(Clone, Copy, Debug)]
pub enum Encoding {
    Single,
    Utf8,
}

/// What the caller asked to count.
#[derive(Clone, Copy, Debug)]
pub struct Wants {
    pub lines: bool,
    pub words: bool,
    pub bytes: bool,
    pub chars: bool,
    pub max_line: bool,
}

impl Wants {
    pub fn standard() -> Wants {
        Wants {
            lines: true,
            words: true,
            bytes: true,
            chars: false,
            max_line: false,
        }
    }
}

/// Whether a count needs only the bytes of a regular file: bytes alone, or characters alone in
/// the single-byte locale, where a character is a byte.
pub fn stat_sized(w: Wants, enc: Encoding) -> bool {
    !w.lines
        && !w.words
        && !w.max_line
        && (w.bytes || w.chars)
        && (matches!(enc, Encoding::Single) || !w.chars)
}

/// Whether character counting can skip word and width state: `-m`, `-lm`, `-cm` or `-lcm`. Word and
/// display-column state both need the decoded scalar, so they keep the streaming walk.
pub fn chars_only(w: Wants) -> bool {
    w.chars && !w.words && !w.max_line
}

/// Whether only lines (and optionally bytes) are wanted: boundary-free for striped counting.
pub fn lines_only(w: Wants) -> bool {
    w.lines && !w.words && !w.chars && !w.max_line
}

/// What GNU `wc` stats an input for: a regular file's size sets the print width and can answer a
/// byte-only count without reading, a pipe or device raises the width to seven, and an input it
/// could not stat (`statted == false`) counts for nothing.
#[derive(Clone, Copy, Debug)]
pub struct Sized {
    pub statted: bool,
    pub regular: bool,
    pub len: u64,
    pub rest: u64,
}

impl Sized {
    pub fn missing() -> Sized {
        Sized {
            statted: false,
            regular: false,
            len: 0,
            rest: 0,
        }
    }
}

/// The running counts, plus the state that survives a chunk boundary: whether a word is open,
/// the display column of the current line, and the UTF-8 scalar being assembled.
#[derive(Clone, Copy, Debug)]
pub struct Counts {
    pub lines: u64,
    pub words: u64,
    pub bytes: u64,
    pub chars: u64,
    pub max_line: u64,
    pub in_word: bool,
    pub linepos: u64,
    pub need: u8,
    pub cp: u32,
    pub lo: u8,
    pub hi: u8,
    pub enc: Encoding,
}

impl Counts {
    pub fn new(enc: Encoding) -> Counts {
        Counts {
            lines: 0,
            words: 0,
            bytes: 0,
            chars: 0,
            max_line: 0,
            in_word: false,
            linepos: 0,
            need: 0,
            cp: 0,
            lo: 128,
            hi: 191,
            enc,
        }
    }
}

/// Saturating `u64` addition so huge counts or multi-file totals never trap or wrap.
#[inline]
pub(crate) fn sat_add(a: u64, b: u64) -> u64 {
    a.saturating_add(b)
}

/// The encoding a locale name asks for: UTF-8 only when an explicit `.UTF-8` / `.utf8` codeset
/// is present (case-insensitive, before any `@modifier`); unset, `C`, `POSIX`, `en_US`, or any
/// unrecognized locale defaults to POSIX `C` single-byte mode like GNU `wc`.
pub fn locale_encoding(name: &str) -> Encoding {
    let mut at: u64 = 0;
    let mut dot: u64 = name.len() as u64;
    let mut modifier: u64 = name.len() as u64;
    while at < name.len() as u64 {
        let b: u8 = name.as_bytes()[at as usize];
        if b == b'.' {
            if dot == name.len() as u64 {
                dot = at;
            }
        } else if b == b'@' {
            modifier = at;
            break;
        }
        at = at + 1;
    }
    if dot < modifier {
        let codeset = &name[(dot + 1) as usize..modifier as usize];
        if codeset.eq_ignore_ascii_case("UTF-8") || codeset.eq_ignore_ascii_case("UTF8") {
            Encoding::Utf8
        } else {
            Encoding::Single
        }
    } else {
        Encoding::Single
    }
}

/// Resolves the active encoding for target OS `os` (`2` = Windows) given the first non-empty
/// POSIX locale variable (`LC_ALL`, `LC_CTYPE`, `LANG`). When none are set, Windows defaults to
/// UTF-8 while POSIX defaults to `C` single-byte mode; explicit `C`/`POSIX` wins on every OS.
pub fn encoding_for_os(os: u8, name: &str) -> Encoding {
    if name.is_empty() && os == 2 {
        return Encoding::Utf8;
    }
    locale_encoding(name)
}

/// The encoding `LC_ALL`, then `LC_CTYPE`, then `LANG` names; with none of them set, Windows
/// defaults to UTF-8 and POSIX defaults to `C` single-byte mode.
pub fn encoding() -> Encoding {
    let mut name: Str = rt::sys::env::var("LC_ALL").unwrap_or_default();
    if name.is_empty() {
        name = rt::sys::env::var("LC_CTYPE").unwrap_or_default();
    }
    if name.is_empty() {
        name = rt::sys::env::var("LANG").unwrap_or_default();
    }
    encoding_for_os(target_os() as u8, &name)
}

/// GNU `wc -w`'s white space: ASCII space and controls, glibc's `iswspace` scalars (which
/// include the U+2028 and U+2029 separators), and the non-breaking spaces `c32isnbspace` adds
/// (U+00A0, U+2007, U+202F, U+2060). Every other scalar or byte is a word character, so a C0
/// control, DEL, U+0085 or a byte no UTF-8 sequence decodes still joins or opens a word, exactly
/// as GNU `wc` 9.5 and later count it.
#[inline(always)]
pub fn is_word_space(cp: u32) -> bool {
    if cp < 5760 {
        return cp == 32 || cp.wrapping_sub(9) <= 4 || cp == 160;
    }
    if cp > 8288 {
        return cp == 12288;
    }
    cp == 5760
        || cp.wrapping_sub(8192) <= 10
        || cp.wrapping_sub(8232) <= 1
        || cp == 8239
        || cp == 8287
        || cp == 8288
}

#[inline]
pub const fn in_range(x: u64, lo: u64, hi: u64) -> bool {
    x >= lo && x <= hi
}

/// The display width of scalar `cp`: zero for controls, combining marks and the invisible format
/// characters, two for East Asian wide and fullwidth forms and emoji presentation, one otherwise.
/// The UTF-8 tables come from `std.text` (one pinned Unicode Character Database), and the
/// single-byte locale keeps only printable ASCII one column wide.
#[inline]
pub const fn char_width(cp: u32, enc: Encoding) -> u64 {
    if matches!(enc, Encoding::Single) {
        if cp >= 32 && cp < 127 { 1 } else { 0 }
    } else if cp < 1114112 && (cp < 55296 || cp > 57343) {
        let x: u64 = cp as u64;
        if x >= 0x2630 {
            if in_range(x, 0x2630, 0x2637)
                || in_range(x, 0x268A, 0x268F)
                || in_range(x, 0x1D300, 0x1D356)
                || in_range(x, 0x1D360, 0x1D376)
                || in_range(x, 0x1F1E6, 0x1F1FF)
            {
                // The trigrams, dominoes, monograms and regional indicators the newer database gives
                // emoji presentation: glibc's `wcwidth`, which GNU `wc` calls, gives them one column
                // (so a flag pair is two), and `bwc -L` must agree.
                return 1;
            } else if in_range(x, 0x3248, 0x324F) {
                return 2;
            } else if x == 0x1171E {
                return 0;
            }
        }
        rt::text::char_width(rt::text::Char(cp))
    } else {
        0
    }
}

/// Starts assembling a UTF-8 scalar if `b` is a valid lead byte (`0xC2..=0xF4`).
#[inline(always)]
pub(crate) fn start_utf8_lead(b: u8, need: &mut u8, cp: &mut u32, lo: &mut u8, hi: &mut u8) {
    if b >= 194 && b <= 223 {
        *need = 1;
        *lo = 128;
        *hi = 191;
        *cp = (b & 31) as u32;
    } else if b >= 224 && b <= 239 {
        *need = 2;
        *lo = if b == 224 { 160 } else { 128 };
        *hi = if b == 237 { 159 } else { 191 };
        *cp = (b & 15) as u32;
    } else if b >= 240 && (b <= 244 || (cfg!(target_os = "linux") && b <= 247)) {
        *need = 3;
        *lo = if b == 240 { 144 } else { 128 };
        *hi = if b == 244 && !cfg!(target_os = "linux") {
            143
        } else {
            191
        };
        *cp = (b & 7) as u32;
    } else if cfg!(target_os = "linux") && b >= 248 && b <= 253 {
        // GNU wc on glibc uses mbrtowc, which also accepts minimally
        // encoded values above U+10FFFF, through 31 bits (5 or 6 bytes).
        *need = if b < 252 { 4 } else { 5 };
        *lo = if b == 248 {
            136
        } else if b == 252 {
            132
        } else {
            128
        };
        *hi = 191;
        *cp = if b < 252 {
            (b & 3) as u32
        } else {
            (b & 1) as u32
        };
    }
}

/// One byte of the shared walk: newline, carriage return and form feed end `-L`'s line, tab
/// advances to the next multiple of eight, a complete scalar is one `-m` character and adds its
/// width, and a byte that cannot continue the scalar being assembled abandons that scalar and is
/// read again from a clean state, so a truncated lead never swallows the byte after it. The
/// abandoned lead is one encoding error, which `-w` words and `-m` passes over. In the
/// single-byte locale every byte is a character and only printable ASCII has width; both locales
/// word every byte or scalar but white space.
pub fn step(c: &mut Counts, b: u8, w: Wants) {
    if b == b'\n' || b == 12 || b == b'\r' {
        end_pending(c, w);
        if w.chars {
            c.chars = sat_add(c.chars, 1);
        }
        if w.max_line {
            if c.linepos > c.max_line {
                c.max_line = c.linepos;
            }
            c.linepos = 0;
        }
        if w.words {
            c.in_word = false;
        }
        return;
    }
    if b == b'\t' {
        end_pending(c, w);
        if w.chars {
            c.chars = sat_add(c.chars, 1);
        }
        if w.max_line {
            c.linepos = sat_add(c.linepos, 8 - (c.linepos & 7));
        }
        if w.words {
            c.in_word = false;
        }
        return;
    }
    if matches!(c.enc, Encoding::Single) {
        if w.chars {
            c.chars = sat_add(c.chars, 1);
        }
        // White space is the ASCII set above plus VT and the non-breaking U+00A0 byte; everything
        // else, high bytes and controls included, words. Only printable ASCII has width.
        if b == b' ' || b == 11 || b == 160 {
            if w.max_line && b == b' ' {
                c.linepos = sat_add(c.linepos, 1);
            }
            if w.words {
                c.in_word = false;
            }
            return;
        }
        if w.max_line && b >= b'!' && b < 127 {
            c.linepos = sat_add(c.linepos, 1);
        }
        if w.words && !c.in_word {
            c.words = sat_add(c.words, 1);
            c.in_word = true;
        }
        return;
    }
    if c.need > 0 {
        if (b & 192) == 128 && b >= c.lo && b <= c.hi {
            c.cp = (c.cp << 6) | (b & 63) as u32;
            c.need = c.need - 1;
            c.lo = 128;
            c.hi = 191;
            if c.need == 0 {
                if w.chars {
                    c.chars = sat_add(c.chars, 1);
                }
                if w.max_line {
                    c.linepos = sat_add(c.linepos, char_width(c.cp, c.enc));
                }
                {
                    let cp = c.cp;
                    word_char(c, cp, w)
                };
            }
        } else {
            // The lead being assembled cannot continue: it is one encoding error, still a word
            // byte, and this byte is read again from a clean state.
            c.need = 0;
            c.cp = 0;
            c.lo = 128;
            c.hi = 191;
            word_error(c, w);
            fresh(c, b, w);
        }
        return;
    }
    fresh(c, b, w);
}

/// `b` as the first byte of a scalar: an ASCII byte is one character, a valid lead opens a
/// scalar, and a stray continuation or an impossible lead is one encoding error.
pub fn fresh(c: &mut Counts, b: u8, w: Wants) {
    if b < 128 {
        if w.chars {
            c.chars = sat_add(c.chars, 1);
        }
        if w.max_line && b >= b' ' && b < 127 {
            c.linepos = sat_add(c.linepos, 1);
        }
        word_char(c, b as u32, w);
        return;
    }
    let mut need: u8 = 0;
    let mut cp: u32 = 0;
    let mut lo: u8 = 128;
    let mut hi: u8 = 191;
    start_utf8_lead(b, &mut need, &mut cp, &mut lo, &mut hi);
    c.need = need;
    c.cp = cp;
    c.lo = lo;
    c.hi = hi;
    if need == 0 {
        word_error(c, w);
    }
}

/// One complete scalar seen by `-w`: white space closes a word and anything else opens one.
pub fn word_char(c: &mut Counts, cp: u32, w: Wants) {
    if !w.words {
        return;
    }
    if is_word_space(cp) {
        c.in_word = false;
    } else if !c.in_word {
        c.words = sat_add(c.words, 1);
        c.in_word = true;
    }
}

/// One byte GNU `wc` cannot decode (a stray continuation, an impossible lead, or a lead cut off
/// by end of input): no character and no column, but not white space, so `-w` counts it as a
/// word byte and it opens a word like any other.
pub fn word_error(c: &mut Counts, w: Wants) {
    if w.words && !c.in_word {
        c.words = sat_add(c.words, 1);
        c.in_word = true;
    }
}

/// The scalar being assembled is cut off by the white-space byte `step` is about to read: every
/// byte of it is one encoding error before that byte's own meaning, so it words first.
#[inline]
pub(crate) fn end_pending(c: &mut Counts, w: Wants) {
    if c.need > 0 {
        c.need = 0;
        c.cp = 0;
        c.lo = 128;
        c.hi = 191;
        word_error(c, w);
    }
}

/// Adds one chunk's counts. Lines-only, chars-only, words/default and `-L` each take a single-pass
/// 64-byte vector path; malformed UTF-8 falls back cleanly to the exact scalar walker. In the
/// single-byte locale a character is a byte, so `-m` never walks the bytes at all.
pub fn scan(c: &mut Counts, d: &[u8], w: Wants) {
    c.bytes = sat_add(c.bytes, d.len() as u64);
    let mut counted: Wants = w;
    if matches!(c.enc, Encoding::Single) && w.chars {
        c.chars = sat_add(c.chars, d.len() as u64);
        counted = Wants {
            lines: w.lines,
            words: w.words,
            bytes: w.bytes,
            chars: false,
            max_line: w.max_line,
        };
    }
    if !counted.words && !counted.chars && !counted.max_line {
        if counted.lines {
            c.lines = sat_add(c.lines, count_newlines(d));
        }
        return;
    }
    if !counted.max_line {
        if counted.words {
            scan_words_fast(c, d, counted);
        } else {
            scan_chars_only(c, d, counted);
        }
        return;
    }
    scan_max_line(c, d, counted);
}

/// A stream's last line counts even without a trailing newline, and a UTF-8 scalar the input ends
/// inside is one encoding error: `-w` words it, as GNU `wc` does, and `-m` never counted it.
pub fn finish(c: &mut Counts, w: Wants) -> Counts {
    if c.linepos > c.max_line {
        c.max_line = c.linepos;
    }
    if c.need > 0 {
        word_error(c, w);
        c.need = 0;
        c.cp = 0;
        c.lo = 128;
        c.hi = 191;
    }
    *c
}

/// Adds `other`'s counts onto `c` with `u64` saturation, for a multi-file total.
pub fn add(c: &mut Counts, other: Counts) {
    c.lines = sat_add(c.lines, other.lines);
    c.words = sat_add(c.words, other.words);
    c.bytes = sat_add(c.bytes, other.bytes);
    c.chars = sat_add(c.chars, other.chars);
    if other.max_line > c.max_line {
        c.max_line = other.max_line;
    }
}

/// Where to count: standard input (`-`) or a lossless OS path.
#[derive(Debug)]
pub enum Source {
    Stdin,
    File(OsPath),
}

/// Stats `path` following symlinks (`fstatat(AT_FDCWD, path, 0)`), rejecting embedded NULs.
pub fn stat_follow(path: &[u8]) -> Option<Stat> {
    let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
    let res: Option<Stat> = match 'try_2: {
        let st: CStat = match cwd.fstatat_bytes(path, 0) {
            Ok(v) => v,
            Err(e) => break 'try_2 Err(e),
        };
        Ok(Some(rt::sys::stat_meta(st)))
    } {
        Ok(v) => v,
        Err(Errno { .. }) => None,
    };
    let _handed_back: i32 = rt::DirFd::into_raw(cwd);
    res
}

/// Opens `path` read-only via `openat(AT_FDCWD, path, O_RDONLY)`.
pub(crate) fn open_read_path(path: &[u8]) -> Result<Fd, IoError> {
    let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
    let res: Result<Fd, i32> = match 'try_3: {
        Ok(Ok(match cwd.open_at_bytes(path, rt::os::O_RDONLY, 0) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(Errno { code }) => Err(code),
    };
    let _handed_back: i32 = rt::DirFd::into_raw(cwd);
    match res {
        Ok(fd) => Ok(fd),
        Err(code) => Err(rt::sys::io_of(code, &rt::text::from_utf8_lossy(path))),
    }
}

/// What `stat(2)` (following symlinks) reports for `path`, in the shape the print width and the
/// byte-only fast path need: a missing or broken path answers `statted == false`.
pub fn probe_path(path: &[u8]) -> Sized {
    match stat_follow(path) {
        Some(value) => Sized {
            statted: true,
            regular: matches!(value.kind, FileKind::File),
            len: value.len,
            rest: value.len,
        },
        None => Sized::missing(),
    }
}

/// What standard input reports: `fstat(0)`'s size for the print width, and the bytes left from
/// its current offset for a byte-only count, so `bwc -c < huge` never reads a byte.
pub fn probe_stdin() -> Sized {
    let fd: Fd = rt::os::from_raw(0);
    let st: Option<Stat> = match 'try_4: {
        Ok(Some(match rt::sys::fs::stat_fd(fd) {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(IoError { .. }) => None,
    };
    let _handed_back: i32 = rt::os::into_raw(fd);
    match st {
        Some(value) => {
            let regular: bool = matches!(value.kind, FileKind::File);
            let pos: u64 = if regular { current_offset() } else { 0 };
            Sized {
                statted: true,
                regular,
                len: value.len,
                rest: if regular && value.len > pos {
                    value.len - pos
                } else {
                    0
                },
            }
        }
        None => Sized::missing(),
    }
}

/// The offset standard input sits at, read with `lseek(0, 0, SEEK_CUR)` so nothing moves, or zero
/// when the descriptor does not seek.
pub fn current_offset() -> u64 {
    let fd: Fd = rt::os::from_raw(0);
    let pos: u64 = match rt::Fd::lseek(fd, 0, rt::os::SEEK_CUR) {
        Ok(v) => v,
        Err(Errno { .. }) => 0,
    };
    let _handed_back: i32 = rt::os::into_raw(fd);
    pos
}

/// Trusted `st_size` on open descriptor `raw`, or `None` when the descriptor must be read: a
/// regular file with allocated blocks always holds, and a zero-block sparse regular file holds on
/// non-kernfs filesystems. Linux pseudo-filesystems (`/sys/kernel/fscaps` reports 4096 bytes
/// while reading `1\n`) are rejected via `fstatfs(2)` so they are counted by reading.
pub(crate) fn raw_size_holds(raw: i32) -> Option<u64> {
    let fd: Fd = rt::os::from_raw(raw);
    let st_opt: Option<CStat> = match 'try_5: {
        Ok(Some(match fd.fstat() {
            Ok(v) => v,
            Err(e) => break 'try_5 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(Errno { .. }) => None,
    };
    let _handed_back: i32 = rt::os::into_raw(fd);
    let st: CStat = match st_opt {
        Some(value) => value,
        None => return None,
    };
    let meta: Stat = rt::sys::stat_meta(st);
    if !matches!(meta.kind, FileKind::File) {
        return None;
    }
    if rt::sys::stat_blocks(st) > 0 {
        return Some(meta.len);
    }
    if !cfg!(target_os = "linux") {
        return Some(meta.len);
    }
    let d: DirFd = rt::DirFd::from_raw(raw);
    let trusts: bool = !d.is_linux_kernfs();
    let _handed_back_dir: i32 = rt::DirFd::into_raw(d);
    if trusts { Some(meta.len) } else { None }
}

/// The bytes left on `raw` by seeking it to its end (`lseek(raw, 0, SEEK_END)`), which also leaves
/// it there: an `O(1)` count still consumes the stream for the command after it. `None` when the
/// descriptor does not seek or its stat size is not what a read answers, and the count reads.
pub(crate) fn rest_to_end(raw: i32) -> Option<u64> {
    let fd: Fd = rt::os::from_raw(raw);
    let rest: Option<u64> = match 'try_6: {
        let cur: u64 = match rt::Fd::lseek(fd, 0, rt::os::SEEK_CUR) {
            Ok(v) => v,
            Err(e) => break 'try_6 Err(e),
        };
        Ok(if matches!(raw_size_holds(raw), None) {
            None
        } else {
            let end: u64 = match rt::Fd::lseek(fd, 0, rt::os::SEEK_END) {
                Ok(v) => v,
                Err(e) => break 'try_6 Err(e),
            };
            Some(if end > cur { end - cur } else { 0 })
        })
    } {
        Ok(v) => v,
        Err(Errno { .. }) => None,
    };
    let _handed_back: i32 = rt::os::into_raw(fd);
    rest
}

/// The bytes left on standard input, or `None` when it must be read.
pub(crate) fn stdin_rest() -> Option<u64> {
    rest_to_end(0)
}

/// The counts a regular file of `len` bytes answers without reading: bytes, and characters too
/// under the single-byte locale, where a character is a byte.
pub(crate) fn sized_counts(c: &mut Counts, len: u64) -> Counts {
    c.bytes = sat_add(c.bytes, len);
    if matches!(c.enc, Encoding::Single) {
        c.chars = sat_add(c.chars, len);
    }
    *c
}

/// Counts the half-open byte range `lo..hi` of a file of length `len` via positioned reads
/// (`read_at` / `pread`, never `mmap`) into a private `STRIPE_CHUNK` (512 KiB) buffer, leaving the
/// descriptor's file offset untouched.
///
/// Split UTF-8 ownership: a character belongs strictly to the stripe containing its lead byte. If
/// a valid lead is still pending at `hi` (`c.need > 0`) and `hi < len`, read ahead at most
/// `min(len - hi, c.need)` bytes (up to 3 for RFC 3629 UTF-8, or up to 5 on Linux for glibc's
/// 5- and 6-byte extended sequences) and step only `0x80..=0xBF` continuation bytes, stopping at
/// the first non-continuation byte. The following stripe starts fresh at `hi` and ignores those
/// leading continuations as stray bytes. Neither byte nor newline counts include lookahead.
/// Returns `.None` on any short read (e.g. concurrent truncation) or `Errno`.
/// Counts `lo..hi` via positioned reads into caller-supplied `buf` (grown lazily to `STRIPE_CHUNK`
/// when smaller), avoiding duplicate per-file allocations on single-stripe scans.
pub fn count_stripe_into(
    raw: i32,
    lo: u64,
    hi: u64,
    len: u64,
    w: Wants,
    enc: Encoding,
    buf: &mut Bytes,
) -> Option<Counts> {
    if raw < 0 || lo > hi || hi > len || len > rt::sys::MAX_FILE_LEN {
        return None;
    }
    let mut c = Counts::new(enc);
    if lo == hi {
        return Some(finish(&mut c, w));
    }
    if (buf.capacity() as u64) < STRIPE_CHUNK {
        *buf = Bytes::with_capacity(STRIPE_CHUNK as usize);
    }
    let mut at = lo;
    while at < hi {
        buf.clear();
        let n = (hi - at).min(STRIPE_CHUNK);
        let got = match rt::bytes::bytes_::read_at(buf, raw, at, n) {
            Ok(v) => v,
            Err(Errno { .. }) => return None,
        };
        if got != n {
            return None;
        }
        scan(&mut c, buf, w);
        at += n;
    }
    if c.need > 0 && hi < len {
        let n = (len - hi).min(c.need as u64);
        buf.clear();
        let got = match rt::bytes::bytes_::read_at(buf, raw, hi, n) {
            Ok(v) => v,
            Err(Errno { .. }) => return None,
        };
        if got != n {
            return None;
        }
        for i in 0..n {
            let b = buf[i as usize];
            if (b & 192) != 128 {
                break;
            }
            step(&mut c, b, w);
        }
    }
    Some(finish(&mut c, w))
}

/// Count `0..len` from `raw` into caller-owned `buf` and recheck `raw_size_holds(raw) == len`
/// before returning `.Some`, so a descriptor that grew or shrank during positioned reads falls
/// back cleanly to `count_opened_fd`'s sequential streaming loop from byte zero.
pub fn count_stripe_into_checked(
    raw: i32,
    len: u64,
    w: Wants,
    enc: Encoding,
    buf: &mut Bytes,
) -> Option<Counts> {
    let Some(single) = count_stripe_into(raw, 0, len, len, w, enc, buf) else {
        return None;
    };
    let Some(cur_len) = raw_size_holds(raw) else {
        return None;
    };
    if cur_len != len {
        return None;
    }
    Some(single)
}

pub fn count_stripe(
    raw: i32,
    lo: u64,
    hi: u64,
    len: u64,
    w: Wants,
    enc: Encoding,
) -> Option<Counts> {
    let mut buf = Bytes::new();
    count_stripe_into(raw, lo, hi, len, w, enc, &mut buf)
}

/// Splits `0..end` (within a file of length `len`) into `width` balanced contiguous stripes
/// (`cuts[k]..cuts[k + 1]`) and scans them concurrently with `std.tasks.par_map` over positioned
/// `read_at` reads (no `mmap`; `width == 1` runs inline). Valid only for additive, boundary-free
/// flag sets: UTF-8 `chars_only` (`-m`, `-lm`, `-cm`, `-lcm`) and `lines_only` (`-l`, `-lc`).
///
/// Positioned reads leave `raw`'s offset untouched on a short read, `Errno`, or trailing `fstat`
/// via `raw_size_holds` failing or reporting a descriptor size different from `len`, so returning
/// `.None` lets `count_opened_fd` fall back cleanly to the sequential streaming loop from byte zero
/// and surface any real I/O error.
pub fn count_stripes(
    raw: i32,
    len: u64,
    w: Wants,
    enc: Encoding,
    width: u64,
    end: u64,
) -> Option<Counts> {
    if width == 1 {
        let Some(single) = count_stripe(raw, 0, end, len, w, enc) else {
            return None;
        };
        let Some(cur_len) = raw_size_holds(raw) else {
            return None;
        };
        if cur_len != len {
            return None;
        }
        return Some(single);
    }
    // Stripe `k` is `cuts[k]..cuts[k + 1]`; each cut splits its prefix as `hi / k * (k - 1)`.
    let mut cuts: Vec<u64> = vec![0; (width + 1) as usize];
    cuts[width as usize] = end;
    for j in 0..width - 1 {
        let k = width - j;
        cuts[(k - 1) as usize] = cuts[k as usize] / k * (k - 1);
    }
    let mut ks: Vec<u64> = Vec::with_capacity(width as usize);
    for k in 0..width {
        ks.push(k);
    }
    let parts = rt::tasks::par_map(&ks, |&k| {
        count_stripe(raw, cuts[k as usize], cuts[(k + 1) as usize], len, w, enc)
    });
    let Some(mut total) = parts[0] else {
        return None;
    };
    for k in 1..width {
        let Some(part) = parts[k as usize] else {
            return None;
        };
        add(&mut total, part);
    }
    let Some(cur_len) = raw_size_holds(raw) else {
        return None;
    };
    if cur_len != len {
        return None;
    }
    Some(total)
}

/// Searches `[start, min(limit, start + NL_PROBE_MAX))` on `raw` for the first `'\n'` byte via
/// positioned reads (`read_at`, starting at 4 KiB and growing to 64 KiB for long lines) and returns
/// the offset immediately after it (`pos + 1`), or `.None` on invalid bounds, short read, `Errno`,
/// or if no newline lies inside the window. Because `'\n'` terminates any pending UTF-8 sequence,
/// closes any open word, and flushes `linepos` to `max_line`, every stripe ending on `'\n'` resets
/// all `Counts` boundary state for all flag combinations (`-l`, `-w`, `-c`, `-m`, `-L`).
pub fn find_newline_cut(raw: i32, start: u64, limit: u64) -> Option<u64> {
    if raw < 0 || start >= limit || start > rt::sys::MAX_FILE_LEN {
        return None;
    }
    let span: u64 = (limit - start).min(NL_PROBE_MAX);
    let stop: u64 = start + span;
    let mut buf: Bytes = Bytes::with_capacity(4096);
    let mut at: u64 = start;
    let mut step_sz: u64 = 4096;
    while at < stop {
        buf.clear();
        let want: u64 = (stop - at).min(step_sz);
        let got: u64 = match rt::bytes::bytes_::read_at(&mut buf, raw, at, want) {
            Ok(v) => v,
            Err(Errno { .. }) => return None,
        };
        if got != want {
            return None;
        }
        let view = &buf[..];
        let pos: u64 = rt::bytes::find_byte(view, 0, view.len() as u64, 10);
        if pos < view.len() as u64 {
            return Some(at + pos + 1);
        }
        at += got;
        if step_sz < 65_536 {
            step_sz = step_sz << 2u64;
        }
    }
    None
}

/// Counts a newline-delimited half-open stripe `lo..hi` (`hi <= end`) via positioned `read_at`
/// reads. For every non-final stripe (`hi < end`), verifies the actual final byte read is `'\n'`
/// (catching a cut-boundary newline change between cut discovery and scanning); returns `.None` on
/// any invalid range, short read, `Errno`, or missing delimiter so the caller falls back sequentially.
pub fn count_stripe_nl(
    raw: i32,
    lo: u64,
    hi: u64,
    end: u64,
    w: Wants,
    enc: Encoding,
) -> Option<Counts> {
    if raw < 0 || lo > hi || hi > end {
        return None;
    }
    let mut c: Counts = Counts::new(enc);
    if lo == hi {
        return Some(finish(&mut c, w));
    }
    let mut buf: Bytes = Bytes::with_capacity(STRIPE_CHUNK as usize);
    let mut at: u64 = lo;
    while at < hi {
        buf.clear();
        let n: u64 = (hi - at).min(STRIPE_CHUNK);
        let got: u64 = match rt::bytes::bytes_::read_at(&mut buf, raw, at, n) {
            Ok(v) => v,
            Err(Errno { .. }) => return None,
        };
        if got != n {
            return None;
        }
        let view = &buf[..];
        if view.len() as u64 != n {
            return None;
        }
        if at + n == hi && hi < end && view[(n - 1) as usize] != 10 {
            return None;
        }
        scan(&mut c, view, w);
        at += n;
    }
    Some(finish(&mut c, w))
}

/// Computes `width + 1` monotonically non-decreasing stripe endpoints for `0..end` (`cuts[0] == 0`,
/// `cuts[width] == end`, each interior cut `cuts[1..width]` strictly increasing and landing
/// immediately after a `'\n'` found by `find_newline_cut`). Runs without `std.tasks.Tasks` so
/// callers can reject newline-poor files before starting the worker pool.
pub fn plan_newline_cuts(raw: i32, end: u64, width: u64) -> Option<Vec<u64>> {
    if raw < 0 || width <= 1 || width > MAX_STRIPES || end < width || end > rt::sys::MAX_FILE_LEN {
        return None;
    }
    let mut cuts: Vec<u64> = vec![0; (width + 1) as usize];
    cuts[width as usize] = end;
    let mut k: u64 = 1;
    while k < width {
        let target: u64 = (end / width) * k;
        let start: u64 = if target > cuts[(k - 1) as usize] {
            target
        } else {
            cuts[(k - 1) as usize]
        };
        let Some(cut) = find_newline_cut(raw, start, end) else {
            return None;
        };
        if cut <= cuts[(k - 1) as usize] || cut > end {
            return None;
        }
        cuts[k as usize] = cut;
        k += 1;
    }
    Some(cuts)
}

/// Scans `0..end` concurrently across pre-validated `cuts` (`cuts[0] == 0`, `cuts[width] == end`,
/// `cuts[1..width]` strictly increasing and `<= end`) via `std.tasks.par_map`. Each non-final
/// stripe verifies its trailing byte is `'\n'`, totals merge with saturating `add()`, and a
/// trailing `raw_size_holds(raw)` recheck rejects concurrent growth or truncation.
pub fn count_stripes_nl_cuts(
    raw: i32,
    end: u64,
    w: Wants,
    enc: Encoding,
    cuts: &[u64],
) -> Option<Counts> {
    if raw < 0
        || end > rt::sys::MAX_FILE_LEN
        || cuts.len() < 3
        || cuts.len() as u64 > MAX_STRIPES + 1
    {
        return None;
    }
    let width: u64 = cuts.len() as u64 - 1;
    if cuts[0] != 0 || cuts[width as usize] != end {
        return None;
    }
    for k in 1u64..width {
        if cuts[k as usize] <= cuts[(k - 1) as usize] || cuts[k as usize] > end {
            return None;
        }
    }
    let mut ks: Vec<u64> = Vec::with_capacity(width as usize);
    for idx in 0u64..width {
        ks.push(idx);
    }
    let parts: Vec<Option<Counts>> = rt::tasks::par_map(&ks, |&idx| {
        count_stripe_nl(
            raw,
            cuts[idx as usize],
            cuts[(idx + 1) as usize],
            end,
            w,
            enc,
        )
    });
    if parts.len() as u64 != width {
        return None;
    }
    let Some(mut total) = parts[0] else {
        return None;
    };
    for idx in 1u64..width {
        let Some(part) = parts[idx as usize] else {
            return None;
        };
        add(&mut total, part);
    }
    let Some(cur_len) = raw_size_holds(raw) else {
        return None;
    };
    if cur_len != end {
        return None;
    }
    Some(total)
}

/// Splits `0..end` into up to `width` newline-aligned stripes and scans them concurrently via
/// `std.tasks.par_map`. Safe for every flag combination (`-l`, `-w`, `-c`, `-m`, `-L`) because each
/// interior cut lands immediately after a verified `'\n'`. Returns `.None` (leaving `raw`'s offset
/// untouched) so the caller falls back sequentially if `width <= 1`, `width > MAX_STRIPES`,
/// `end < width`, any cut lacks a newline inside its `NL_PROBE_MAX` search window, interior cuts
/// are not strictly increasing (the final interior cut `cuts[width - 1]` may equal `end`, leaving
/// a safe empty trailing stripe), any stripe encounters a short read, `Errno`, or cut-boundary
/// newline change, or a trailing `fstat` via `raw_size_holds` fails or reports a descriptor size
/// different from `end`. In-place same-size byte overwrites between stripes are not detected,
/// matching standard `read_at` snapshotting.
pub fn count_stripes_nl(raw: i32, end: u64, w: Wants, enc: Encoding, width: u64) -> Option<Counts> {
    let Some(cuts) = plan_newline_cuts(raw, end, width) else {
        return None;
    };
    count_stripes_nl_cuts(raw, end, w, enc, &cuts)
}

/// Uses the `fstat` size shortcut when `stat_sized` holds. Otherwise, on non-Windows regular files
/// of at least `STRIPE_MIN` (8 MiB) whose `raw_size_holds` succeeds, runs up to `MAX_STRIPES` (4)
/// parallel positioned-read (`read_at`) stripes via `count_stripes` for UTF-8 `chars_only`
/// (`-m`, `-lm`, `-cm`, `-lcm`) or `lines_only` (`-l`, `-lc`) (reusing `buf` via
/// `count_stripe_into_checked` when `width <= 1`, including its trailing `raw_size_holds` size
/// recheck), or via newline-aligned `count_stripes_nl_cuts` for all
/// other flag combinations when `std.os.cpu_count() > 1` and `Tasks.width() > 1`. `raw_size_holds`,
/// `std.os.cpu_count()`, and (for non-additive flags) `plan_newline_cuts` are all checked before
/// `Tasks.width()` so tiny files, non-regular descriptors, single-CPU affinities, and files whose
/// cuts lack a newline do not start the task pool. If striping is ineligible or returns `.None`,
/// falls back to streaming sequentially from byte zero through `buf`.
pub(crate) fn count_opened_fd(
    opened: Fd,
    w: Wants,
    enc: Encoding,
    known: Sized,
    sized: bool,
    known_checked: bool,
    buf: &mut Bytes,
) -> Result<Counts, IoError> {
    let mut c: Counts = Counts::new(enc);
    let raw: i32 = rt::os::into_raw(opened);
    let fd: Fd = rt::os::from_raw(raw);
    let _fd_guard = Scoped::new(fd, rt::sys::close_quiet);
    if sized && known.regular && known.rest > 0 {
        if let Some(actual) = raw_size_holds(raw)
            && actual > 0
        {
            return Ok(sized_counts(&mut c, actual));
        }
    }
    let size_may_stripe: bool = !known_checked || (known.regular && known.len >= STRIPE_MIN);
    if size_may_stripe {
        let additive_stripe: bool =
            (matches!(enc, Encoding::Utf8) && chars_only(w)) || lines_only(w);
        let cpus: u64 = rt::os::cpu_count();
        if additive_stripe || cpus > 1 {
            if let Some(bytes) = raw_size_holds(raw)
                && bytes >= STRIPE_MIN
            {
                if additive_stripe {
                    let pool_w: u64 = if cpus > 1 { rt::tasks::width() } else { 1 };
                    let width: u64 = pool_w.min(MAX_STRIPES);
                    let result: Option<Counts> = if width <= 1 {
                        count_stripe_into_checked(raw, bytes, w, enc, buf)
                    } else {
                        count_stripes(raw, bytes, w, enc, width, bytes)
                    };
                    if let Some(done) = result {
                        return Ok(done);
                    }
                } else {
                    let cand_w: u64 = cpus.min(MAX_STRIPES);
                    if let Some(cuts) = plan_newline_cuts(raw, bytes, cand_w) {
                        let pool_w: u64 = rt::tasks::width().min(MAX_STRIPES);
                        if pool_w > 1 {
                            let result: Option<Counts> = if pool_w == cand_w {
                                count_stripes_nl_cuts(raw, bytes, w, enc, &cuts)
                            } else {
                                count_stripes_nl(raw, bytes, w, enc, pool_w)
                            };
                            if let Some(done) = result {
                                return Ok(done);
                            }
                        }
                    }
                }
            }
        }
    }
    if (buf.capacity() as u64) < READ_CHUNK {
        *buf = Bytes::with_capacity(READ_CHUNK as usize);
    }
    loop {
        buf.clear();
        let got: u64 = rt::sys::fs::read_some(fd, buf)?;
        if got == 0 {
            break;
        }
        scan(&mut c, buf, w);
    }
    Ok(finish(&mut c, w))
}

/// Counts the file at raw OS path `path`, reusing `buf` (allocated lazily to `READ_CHUNK` only
/// when reading). When `known_checked` is true, `known` is trusted to skip the open-fd `fstat`
/// before checking the striped fast path on small files.
pub fn count_file_bytes(
    path: &[u8],
    w: Wants,
    enc: Encoding,
    known: Sized,
    known_checked: bool,
    buf: &mut Bytes,
) -> Result<Counts, IoError> {
    let opened: Fd = open_read_path(path)?;
    count_opened_fd(
        opened,
        w,
        enc,
        known,
        stat_sized(w, enc),
        known_checked,
        buf,
    )
}

/// Counts `src` through caller-owned `buf` (allocated lazily to `READ_CHUNK` only when reading);
/// the descriptor closes on every path. When `known_checked` is true, `known` is trusted to skip
/// the open-fd `fstat` before checking the striped fast path on small files.
pub fn count_source_buf(
    src: &Source,
    w: Wants,
    enc: Encoding,
    known: Sized,
    known_checked: bool,
    buf: &mut Bytes,
) -> Result<Counts, IoError> {
    match src {
        Source::File(path) => count_file_bytes(path.view_of(), w, enc, known, known_checked, buf),
        Source::Stdin => {
            let mut c: Counts = Counts::new(enc);
            if stat_sized(w, enc) && known.regular && known.rest > 0 {
                if let Some(rest) = stdin_rest() {
                    return Ok(sized_counts(&mut c, rest));
                }
            }
            if (buf.capacity() as u64) < READ_CHUNK {
                *buf = Bytes::with_capacity(READ_CHUNK as usize);
            }
            loop {
                buf.clear();
                let got: u64 = rt::sys::stdio::read_in(buf)?;
                if got == 0 {
                    break;
                }
                scan(&mut c, buf, w);
            }
            Ok(finish(&mut c, w))
        }
    }
}

/// Counts `src` with a 256 KiB buffer budget; the descriptor closes on every path. `known` is the
/// stat the caller took (GNU `wc` stats an input before it reads), so a byte-only count of a
/// non-empty regular file answers from its size and reads nothing, and standard input is seeked
/// to its end so the size answer still consumes it.
pub fn count_source(
    src: &Source,
    w: Wants,
    enc: Encoding,
    known: Sized,
) -> Result<Counts, IoError> {
    let mut buf: Bytes = Bytes::new();
    count_source_buf(src, w, enc, known, false, &mut buf)
}
