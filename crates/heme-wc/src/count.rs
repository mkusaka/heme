//! `apps/bwc/count.blood`.
use crate::*;

/// The bytes one streaming read asks for: small enough to stay out of RSS, large enough that
/// syscalls vanish under the scan.
pub const READ_CHUNK: u64 = 262144;

/// Thresholds for parallel positioned-read (`read_at`, never `mmap`) striping on non-Windows
/// regular files whose `fstat` size holds (see `count_range_additive` and `count_range_segments`):
/// - `STRIPE_MIN`: minimum remaining byte span (8 MiB) to amortize worker startup.
/// - `MAX_STRIPES`: upper bound on concurrent workers (further clamped by `Tasks.width()`).
/// - `STRIPE_CHUNK`: per-worker `read_at` buffer size (512 KiB).
pub const STRIPE_MIN: u64 = 8_388_608;

pub const MAX_STRIPES: u64 = 8;

pub const STRIPE_CHUNK: u64 = 524_288;

/// Dynamic work-stealing tile sizing: 4 MiB target, 2 MiB floor for spans below `width * 4 MiB`,
/// and a 4096-tile cap so huge sparse files never allocate unbounded merge arrays.
pub(crate) const STRIPE_TILE: u64 = 4_194_304;

pub(crate) const STRIPE_TILE_MIN: u64 = 2_097_152;

pub(crate) const MAX_STRIPE_TILES: u64 = 4096;

/// Maximum UTF-8 continuation bytes after one lead (5 covers 6-byte extended sequences on Linux).
pub(crate) const MAX_UTF8_CONT: u64 = 5;

/// Bytes that snap or reset `-L`'s display column (`\t`, `\n`, `\f`, `\r`; skips `\v` = 11).
pub(crate) const LINE_STOPS: ByteSet = rt::ByteSet::of(b"\t\n\x0c\r");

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
            } else if x == 0x3164 || x == 0xFFA0 || x == 0x1171E {
                // glibc's UTF-8 wcwidth gives Hangul fillers U+3164 and U+FFA0 width 0
                // (U+1160 is already 0 in std.text; U+115F stays width 2 in glibc).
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
            end_pending(c, w);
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

pub(crate) fn open_read_flags(path: &[u8], flags: i32) -> Result<Fd, i32> {
    let cwd: DirFd = rt::DirFd::from_raw(rt::os::AT_FDCWD);
    let res: Result<Fd, i32> = match 'try_3: {
        Ok(Ok(match cwd.open_at_bytes(path, flags, 0) {
            Ok(v) => v,
            Err(e) => break 'try_3 Err(e),
        }))
    } {
        Ok(v) => v,
        Err(Errno { code }) => Err(code),
    };
    let _handed_back: i32 = rt::DirFd::into_raw(cwd);
    res
}

/// Opens `path` read-only via `openat(AT_FDCWD, path, O_RDONLY)`.
pub(crate) fn open_read_path(path: &[u8]) -> Result<Fd, IoError> {
    match open_read_flags(path, rt::os::O_RDONLY) {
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
    match rt::sys::stdin_stat() {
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
    seek_raw(0, 0, rt::os::SEEK_CUR).unwrap_or(0)
}

/// Trusted `st_size` on open descriptor `raw`, or `None` when the descriptor must be read: a
/// regular file with allocated blocks always holds, and a zero-block sparse regular file holds on
/// non-kernfs filesystems. Linux pseudo-filesystems (`/sys/kernel/fscaps` reports 4096 bytes
/// while reading `1\n`) are rejected via `fstatfs(2)` so they are counted by reading.
pub(crate) fn raw_size_holds(raw: i32) -> Option<u64> {
    let fd: Fd = rt::os::from_raw(raw);
    let st_opt: Option<CStat> = match 'try_4: {
        Ok(Some(match fd.fstat() {
            Ok(v) => v,
            Err(e) => break 'try_4 Err(e),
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
    let Some(cur) = seek_raw(raw, 0, rt::os::SEEK_CUR) else {
        return None;
    };
    if matches!(raw_size_holds(raw), None) {
        return None;
    }
    let Some(end) = seek_raw(raw, 0, rt::os::SEEK_END) else {
        return None;
    };
    Some(if end > cur { end - cur } else { 0 })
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
        let n = (hi - at).min(STRIPE_CHUNK);
        if !read_exact_at(raw, at, n, buf) {
            return None;
        }
        scan(&mut c, buf, w);
        at += n;
    }
    if c.need > 0 && hi < len {
        let n = (len - hi).min(c.need as u64);
        if !read_exact_at(raw, hi, n, buf) {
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
    checked_counts(raw, len, single)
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

pub(crate) fn checked_counts(raw: i32, expected: u64, c: Counts) -> Option<Counts> {
    if let Some(cur_len) = raw_size_holds(raw)
        && cur_len == expected
    {
        Some(c)
    } else {
        None
    }
}

pub(crate) fn claim_tile(
    next: &Atomic<u64>,
    failed: &Atomic<u64>,
    base: u64,
    end: u64,
    tile: u64,
    n_tiles: u64,
) -> Option<(u64, u64, u64)> {
    if failed.load(rt::sync::Ordering::Relaxed) != 0 {
        return None;
    }
    let idx: u64 = next.fetch_add(1, rt::sync::Ordering::Relaxed);
    if idx >= n_tiles {
        return None;
    }
    let lo: u64 = base + idx * tile;
    let hi: u64 = if end - lo > tile { lo + tile } else { end };
    Some((idx, lo, hi))
}

/// Computes `(tile_bytes, tile_count)` for a non-empty `span` and `width >= 1` workers.
/// Uses 4 MiB tiles for large spans, shrinks down to 2 MiB when `span < width * 4 MiB` so
/// `STRIPE_MIN`-sized inputs still fan out, and grows past 4 MiB above 16 GiB to cap tile count.
pub(crate) fn tile_plan(span: u64, width: u64) -> (u64, u64) {
    let max_default: u64 = MAX_STRIPE_TILES * STRIPE_TILE;
    if span > max_default {
        let raw_tile: u64 = (span - 1) / MAX_STRIPE_TILES + 1;
        let tile: u64 = if raw_tile <= rt::sys::MAX_FILE_LEN - 4095 {
            (raw_tile + 4095) & !4095
        } else {
            raw_tile
        };
        return (tile, (span - 1) / tile + 1);
    }
    if span / STRIPE_TILE >= width {
        return (STRIPE_TILE, (span - 1) / STRIPE_TILE + 1);
    }
    let want: u64 = (span / STRIPE_TILE_MIN).max(2);
    let target: u64 = width.min(want.min(span));
    let raw_tile: u64 = (span - 1) / target + 1;
    let tile: u64 = if raw_tile >= 4096 {
        (raw_tile + 4095) & !4095
    } else {
        raw_tile
    };
    (tile, (span - 1) / tile + 1)
}

/// Scans `base..end` (expecting `raw_size_holds(raw) == end`) in dynamic `tile`-byte chunks for
/// additive, boundary-free flag sets (`chars_only` and `lines_only`). Each worker allocates one
/// 512 KiB buffer lazily and reuses it across every chunk it claims.
pub(crate) fn count_range_additive(
    raw: i32,
    base: u64,
    end: u64,
    w: Wants,
    enc: Encoding,
    width: u64,
    tile: u64,
) -> Option<Counts> {
    if raw < 0 || base > end || end > rt::sys::MAX_FILE_LEN || width == 0 {
        return None;
    }
    if base == end {
        return checked_counts(raw, end, Counts::new(enc));
    }
    if tile == 0 {
        return None;
    }
    let n_tiles: u64 = (end - base - 1) / tile + 1;
    let workers: u64 = width.min(MAX_STRIPES).min(n_tiles);
    if workers <= 1 {
        let Some(single) = count_stripe(raw, base, end, end, w, enc) else {
            return None;
        };
        return checked_counts(raw, end, single);
    }
    let next: Atomic<u64> = rt::Atomic::<u64>::new(0);
    let failed: Atomic<u64> = rt::Atomic::<u64>::new(0);
    let parts: Vec<Counts> = rt::tasks::run_workers::<Counts>(workers, |_wi| {
        let mut buf: Bytes = Bytes::new();
        let mut acc: Counts = Counts::new(enc);
        while let Some((_idx, lo, hi)) = claim_tile(&next, &failed, base, end, tile, n_tiles) {
            let Some(part) = count_stripe_into(raw, lo, hi, end, w, enc, &mut buf) else {
                failed.store(1, rt::sync::Ordering::Relaxed);
                break;
            };
            add(&mut acc, part);
        }
        acc
    });
    if failed.load(rt::sync::Ordering::Relaxed) != 0 {
        return None;
    }
    let mut total: Counts = Counts::new(enc);
    for &part in parts.iter() {
        add(&mut total, part);
    }
    checked_counts(raw, end, total)
}

pub(crate) fn read_exact_at(raw: i32, at: u64, n: u64, buf: &mut Bytes) -> bool {
    buf.clear();
    let got: u64 = match rt::bytes::bytes_::read_at(buf, raw, at, n) {
        Ok(v) => v,
        Err(Errno { .. }) => return false,
    };
    got == n && buf.len() as u64 == n
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SegmentKind {
    Origin,
    Interior,
}

/// Boundary summary of one UTF-8-aligned byte range `lo..hi` for exact left-to-right merging.
/// Before the first line break (`\n`, `\f`, `\r`), the column map is `col -> col + pre_tab` when
/// `!pre_has_tab`, or `col -> tab(col + pre_tab) + post_tab` when `pre_has_tab`, because the first
/// tab snaps every starting column to a multiple of 8 so all later tabs share the same phase.
/// When `has_break` is true, `counts.max_line` holds the longest complete line after the first
/// break and `counts.linepos` holds the trailing column after the last break.
#[derive(Debug)]
pub(crate) struct Segment {
    pub(crate) lo: u64,
    pub(crate) hi: u64,
    pub(crate) counts: Counts,
    pub(crate) pre_tab: u64,
    pub(crate) post_tab: u64,
    pub(crate) starts_word: bool,
    pub(crate) pre_has_tab: bool,
    pub(crate) has_break: bool,
}

#[derive(Debug)]
pub(crate) struct IndexedSegment {
    pub(crate) idx: u64,
    pub(crate) seg: Segment,
}

#[derive(Debug)]
pub(crate) struct SegmentScan {
    pub(crate) counts: Counts,
    pub(crate) probe: Counts,
    pub(crate) pre_tab: u64,
    pub(crate) post_tab: u64,
    pub(crate) probe_started: bool,
    pub(crate) probe_done: bool,
    pub(crate) pre_has_tab: bool,
    pub(crate) has_break: bool,
}

/// Number of leading UTF-8 continuation bytes (`0x80..=0xBF`) in `d`, capped at `MAX_UTF8_CONT`.
/// Advancing an interior cut by this count is monotonic and guarantees `step` enters the next
/// segment with `need == 0` (either on a non-continuation byte or past the longest 6-byte lead).
pub(crate) fn leading_utf8_cont(d: &[u8]) -> u64 {
    let lim: u64 = (d.len() as u64).min(MAX_UTF8_CONT);
    let mut i: u64 = 0;
    while i < lim && (d[i as usize] & 192) == 128 {
        i += 1;
    }
    i
}

pub(crate) fn segment_scan_new(enc: Encoding, kind: SegmentKind, w: Wants) -> SegmentScan {
    let is_origin: bool = matches!(kind, SegmentKind::Origin);
    SegmentScan {
        counts: Counts::new(enc),
        probe: Counts::new(enc),
        pre_tab: 0,
        post_tab: 0,
        probe_started: false,
        probe_done: is_origin || !w.words,
        pre_has_tab: false,
        has_break: is_origin || !w.max_line,
    }
}

pub(crate) fn segment_scan_feed(s: &mut SegmentScan, data: &[u8], w: Wants) {
    if data.is_empty() {
        return;
    }
    if !s.probe_done {
        // Step the first token via `step` so Unicode spaces, `0xA0`, and aborted leads match.
        let ww: Wants = Wants {
            lines: false,
            words: true,
            bytes: false,
            chars: false,
            max_line: false,
        };
        let mut i: u64 = 0;
        while i < data.len() as u64 && !s.probe_done {
            step(&mut s.probe, data[i as usize], ww);
            s.probe_started = true;
            if s.probe.need == 0 || s.probe.words > 0 {
                s.probe_done = true;
            }
            i += 1;
        }
    }
    let mut cur = data;
    if !s.has_break && !s.pre_has_tab {
        let pos: u64 = LINE_STOPS
            .find_first(cur, 0)
            .unwrap_or_else(|| cur.len() as u64);
        if pos == cur.len() as u64 {
            scan(&mut s.counts, cur, w);
            return;
        }
        if pos > 0 {
            scan(&mut s.counts, &cur[..pos as usize], w);
        }
        s.pre_tab = s.counts.linepos;
        if cur[pos as usize] == b'\t' {
            scan(&mut s.counts, &cur[pos as usize..(pos + 1) as usize], w);
            s.counts.linepos = 0;
            s.counts.max_line = 0;
            s.pre_has_tab = true;
            cur = &cur[(pos + 1) as usize..cur.len()];
            if cur.is_empty() {
                return;
            }
        } else {
            s.counts.linepos = 0;
            s.counts.max_line = 0;
            s.has_break = true;
            scan(&mut s.counts, &cur[pos as usize..cur.len()], w);
            return;
        }
    }
    if !s.has_break {
        let brk: u64 = rt::bytes::find_byte3(cur, 0, cur.len() as u64, b'\n', 12, b'\r');
        if brk == cur.len() as u64 {
            scan(&mut s.counts, cur, w);
            return;
        }
        if brk > 0 {
            scan(&mut s.counts, &cur[..brk as usize], w);
        }
        s.post_tab = s.counts.linepos;
        s.counts.linepos = 0;
        s.counts.max_line = 0;
        s.has_break = true;
        scan(&mut s.counts, &cur[brk as usize..cur.len()], w);
        return;
    }
    scan(&mut s.counts, cur, w);
}

pub(crate) fn segment_scan_finish(s: SegmentScan, lo: u64, hi: u64, w: Wants) -> Segment {
    let mut c: Counts = s.counts;
    end_pending(&mut c, w);
    let starts_word: bool = if w.words && s.probe_started {
        let mut p: Counts = s.probe;
        end_pending(&mut p, w);
        p.words > 0
    } else {
        false
    };
    let pre_tab: u64 = if !s.has_break && !s.pre_has_tab {
        c.linepos
    } else {
        s.pre_tab
    };
    let post_tab: u64 = if !s.has_break && s.pre_has_tab {
        c.linepos
    } else {
        s.post_tab
    };
    Segment {
        lo,
        hi,
        counts: c,
        pre_tab,
        post_tab,
        starts_word,
        pre_has_tab: s.pre_has_tab,
        has_break: s.has_break,
    }
}

pub(crate) fn apply_line_prefix(col: u64, has_tab: bool, pre_tab: u64, post_tab: u64) -> u64 {
    let at: u64 = sat_add(col, pre_tab);
    if !has_tab {
        return at;
    }
    let stepped: u64 = sat_add(at, 8 - (at & 7));
    sat_add(stepped, post_tab)
}

/// Folds `seg` onto running prefix `acc` (caller invokes `finish` once after the last segment).
pub(crate) fn merge_segment(acc: &mut Counts, seg: &Segment, w: Wants) {
    if seg.counts.bytes == 0 {
        return;
    }
    acc.lines = sat_add(acc.lines, seg.counts.lines);
    acc.bytes = sat_add(acc.bytes, seg.counts.bytes);
    acc.chars = sat_add(acc.chars, seg.counts.chars);
    if w.words {
        let join_word: bool = acc.in_word && seg.starts_word && seg.counts.words > 0;
        let rw: u64 = if join_word {
            seg.counts.words - 1
        } else {
            seg.counts.words
        };
        acc.words = sat_add(acc.words, rw);
        acc.in_word = seg.counts.in_word;
    }
    if w.max_line {
        let joined: u64 =
            apply_line_prefix(acc.linepos, seg.pre_has_tab, seg.pre_tab, seg.post_tab);
        if seg.has_break {
            if joined > acc.max_line {
                acc.max_line = joined;
            }
            if seg.counts.max_line > acc.max_line {
                acc.max_line = seg.counts.max_line;
            }
            acc.linepos = seg.counts.linepos;
        } else {
            acc.linepos = joined;
        }
    }
}

/// Reads and summarizes one tile `orig_lo..orig_hi` within `..end`, advancing interior UTF-8 cuts
/// past up to `MAX_UTF8_CONT` continuation bytes while keeping 512 KiB `read_at` calls aligned.
pub(crate) fn count_segment_into(
    raw: i32,
    orig_lo: u64,
    orig_hi: u64,
    end: u64,
    kind: SegmentKind,
    w: Wants,
    enc: Encoding,
    buf: &mut Bytes,
) -> Option<Segment> {
    if raw < 0 || orig_lo > orig_hi || orig_hi > end || end > rt::sys::MAX_FILE_LEN {
        return None;
    }
    let mut s: SegmentScan = segment_scan_new(enc, kind, w);
    if orig_lo == orig_hi {
        return Some(segment_scan_finish(s, orig_lo, orig_hi, w));
    }
    let want_cap: u64 = if end >= STRIPE_CHUNK {
        STRIPE_CHUNK
    } else {
        (orig_hi - orig_lo + MAX_UTF8_CONT).max(64)
    };
    if (buf.capacity() as u64) < want_cap {
        *buf = Bytes::with_capacity(want_cap as usize);
    }
    let align_lo: bool = matches!(kind, SegmentKind::Interior) && matches!(enc, Encoding::Utf8);
    let align_hi: bool = orig_hi < end && matches!(enc, Encoding::Utf8);
    if align_lo && orig_hi - orig_lo < MAX_UTF8_CONT {
        let peek_lo: u64 = MAX_UTF8_CONT.min(end - orig_lo);
        if !read_exact_at(raw, orig_lo, peek_lo, buf) {
            return None;
        }
        let lo: u64 = orig_lo + leading_utf8_cont(buf);
        let hi: u64 = if align_hi {
            let peek_hi: u64 = MAX_UTF8_CONT.min(end - orig_hi);
            if !read_exact_at(raw, orig_hi, peek_hi, buf) {
                return None;
            }
            orig_hi + leading_utf8_cont(buf)
        } else {
            orig_hi
        };
        if lo > hi {
            return None;
        }
        if lo < hi {
            if !read_exact_at(raw, lo, hi - lo, buf) {
                return None;
            }
            segment_scan_feed(&mut s, buf, w);
        }
        return Some(segment_scan_finish(s, lo, hi, w));
    }
    let mut lo: u64 = orig_lo;
    let mut at: u64 = orig_lo;
    let mut first: bool = true;
    while at < orig_hi {
        let n: u64 = (orig_hi - at).min(STRIPE_CHUNK);
        if !read_exact_at(raw, at, n, buf) {
            return None;
        }
        let view = &*buf;
        let skip: u64 = if first && align_lo {
            leading_utf8_cont(view)
        } else {
            0
        };
        if first {
            lo = orig_lo + skip;
            first = false;
        }
        segment_scan_feed(&mut s, &view[skip as usize..n as usize], w);
        at += n;
    }
    let mut hi: u64 = orig_hi;
    if align_hi {
        let peek: u64 = MAX_UTF8_CONT.min(end - orig_hi);
        if !read_exact_at(raw, orig_hi, peek, buf) {
            return None;
        }
        let view = &*buf;
        let take: u64 = leading_utf8_cont(view);
        hi = orig_hi + take;
        if take > 0 {
            segment_scan_feed(&mut s, &view[..take as usize], w);
        }
    }
    Some(segment_scan_finish(s, lo, hi, w))
}

/// Scans `base..end` (expecting `raw_size_holds(raw) == end`) across dynamic `tile`-byte chunks
/// for arbitrary flag combinations, including files without newlines, merging segments in order.
/// Verifies adjacent aligned cut endpoints match so concurrent cut-byte edits fall back cleanly.
pub(crate) fn count_range_segments(
    raw: i32,
    base: u64,
    end: u64,
    w: Wants,
    enc: Encoding,
    width: u64,
    tile: u64,
) -> Option<Counts> {
    if raw < 0 || base > end || end > rt::sys::MAX_FILE_LEN || width == 0 {
        return None;
    }
    if base == end {
        return checked_counts(raw, end, Counts::new(enc));
    }
    if tile == 0 {
        return None;
    }
    let n_tiles: u64 = (end - base - 1) / tile + 1;
    if n_tiles > MAX_STRIPE_TILES {
        return None;
    }
    let workers: u64 = width.min(MAX_STRIPES).min(n_tiles);
    let next: Atomic<u64> = rt::Atomic::<u64>::new(0);
    let failed: Atomic<u64> = rt::Atomic::<u64>::new(0);
    let batches: Vec<Vec<IndexedSegment>> =
        rt::tasks::run_workers::<Vec<IndexedSegment>>(workers, |_wi| {
            let mut buf: Bytes = Bytes::new();
            let mut out: Vec<IndexedSegment> = Vec::new();
            while let Some((idx, lo, hi)) = claim_tile(&next, &failed, base, end, tile, n_tiles) {
                let kind: SegmentKind = if idx == 0 {
                    SegmentKind::Origin
                } else {
                    SegmentKind::Interior
                };
                let got = count_segment_into(raw, lo, hi, end, kind, w, enc, &mut buf);
                let Some(seg) = got else {
                    failed.store(1, rt::sync::Ordering::Relaxed);
                    break;
                };
                out.push(IndexedSegment { idx, seg });
            }
            out
        });
    if failed.load(rt::sync::Ordering::Relaxed) != 0 {
        return None;
    }
    let mut ordered: Vec<Option<Segment>> = Vec::with_capacity(n_tiles as usize);
    for _i in 0u64..n_tiles {
        ordered.push(None);
    }
    for batch in batches {
        for item in batch {
            let idx: u64 = item.idx;
            if idx >= n_tiles || matches!(ordered[idx as usize], Some(_)) {
                return None;
            }
            ordered[idx as usize] = Some(item.seg);
        }
    }
    let mut acc: Counts = Counts::new(enc);
    let mut expect_lo: u64 = base;
    for slot in ordered {
        let Some(seg) = slot else {
            return None;
        };
        if seg.lo != expect_lo || seg.hi < seg.lo {
            return None;
        }
        expect_lo = seg.hi;
        merge_segment(&mut acc, &seg, w);
    }
    if expect_lo != end {
        return None;
    }
    checked_counts(raw, end, finish(&mut acc, w))
}

pub(crate) fn count_range_parallel(
    raw: i32,
    base: u64,
    end: u64,
    w: Wants,
    enc: Encoding,
    width: u64,
) -> Option<Counts> {
    if base >= end || width <= 1 {
        return None;
    }
    let (tile, _n_tiles): (u64, u64) = tile_plan(end - base, width);
    if chars_only(w) || lines_only(w) {
        count_range_additive(raw, base, end, w, enc, width, tile)
    } else {
        count_range_segments(raw, base, end, w, enc, width, tile)
    }
}

pub(crate) fn seek_raw(raw: i32, offset: i64, whence: i32) -> Option<u64> {
    let fd: Fd = rt::os::from_raw(raw);
    let res: Option<u64> = rt::Fd::lseek(fd, offset, whence).ok();
    let _handed_back: i32 = rt::os::into_raw(fd);
    res
}

/// Counts `[cur, size)` of a seekable regular-file descriptor `raw` in parallel via positioned
/// reads and advances its offset to `size` on success. Returns `.None` leaving the offset at `cur`
/// when `raw` is not a trusted regular file, cannot seek, has fewer than `STRIPE_MIN` bytes left,
/// has at most one worker, fails or changes size mid-read, or fails the final `SEEK_SET`.
pub(crate) fn count_seekable_fd_parallel(raw: i32, w: Wants, enc: Encoding) -> Option<Counts> {
    if raw < 0 || rt::os::cpu_count() <= 1 {
        return None;
    }
    let Some(size) = raw_size_holds(raw) else {
        return None;
    };
    if size < STRIPE_MIN || size > rt::sys::MAX_FILE_LEN {
        return None;
    }
    let Some(cur) = seek_raw(raw, 0, rt::os::SEEK_CUR) else {
        return None;
    };
    if cur >= size || size - cur < STRIPE_MIN {
        return None;
    }
    let width: u64 = rt::tasks::width().min(MAX_STRIPES);
    if width <= 1 {
        return None;
    }
    let Some(done) = count_range_parallel(raw, cur, size, w, enc, width) else {
        return None;
    };
    let Some(landed) = seek_raw(raw, size as i64, rt::os::SEEK_SET) else {
        return None;
    };
    if landed != size {
        let _ = seek_raw(raw, cur as i64, rt::os::SEEK_SET);
        return None;
    }
    Some(done)
}

/// Uses the `fstat` size shortcut when `stat_sized` holds. Otherwise, on non-Windows regular files
/// of at least `STRIPE_MIN` whose `raw_size_holds` succeeds, runs up to
/// `min(Tasks.width(), MAX_STRIPES)` workers over dynamic 4 MiB positioned-read (`read_at`) tiles
/// (reusing `buf` via `count_stripe_into_checked` for additive flags when `width <= 1`, and merging
/// UTF-8-aligned segments for `-w`/`-L` even without newlines). Checks `raw_size_holds` and
/// `std.os.cpu_count()` before `Tasks.width()` so small files, non-regular descriptors, and
/// single-CPU affinities never start the pool. Falls back sequentially from byte zero on `.None`.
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
    if !sized && size_may_stripe {
        let additive: bool = chars_only(w) || lines_only(w);
        let cpus: u64 = rt::os::cpu_count();
        if additive || cpus > 1 {
            if let Some(bytes) = raw_size_holds(raw)
                && bytes >= STRIPE_MIN
            {
                let pool_w: u64 = if cpus > 1 { rt::tasks::width() } else { 1 };
                let width: u64 = pool_w.min(MAX_STRIPES);
                if width > 1 {
                    if let Some(done) = count_range_parallel(raw, 0, bytes, w, enc, width) {
                        return Ok(done);
                    }
                } else if additive {
                    if let Some(done) = count_stripe_into_checked(raw, bytes, w, enc, buf) {
                        return Ok(done);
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

#[derive(Debug)]
pub(crate) struct IndexedFile {
    pub(crate) idx: u64,
    pub(crate) outcome: Result<Counts, IoKind>,
}

/// Reusable per-worker scratch for `count_file_batch`, keeping one read buffer alive across
/// every file and every bounded batch in a multi-file invocation.
#[derive(Debug)]
pub(crate) struct FileWorkerSlot {
    pub(crate) buf: Bytes,
    pub(crate) out: Vec<IndexedFile>,
}

/// Linux `O_PATH` (`<asm-generic/fcntl.h>`, shared by `x86_64` and `aarch64`).
pub(crate) const LINUX_O_PATH: i32 = 0x0020_0000;

/// Linux-only: `O_PATH` avoids FIFO rendezvous, and `/dev/fd/N` opens a fresh regular-file offset.
pub(crate) fn supports_file_batch(os: Os) -> bool {
    matches!(os, Os::Linux)
}

/// Counts one pre-statted regular-file operand directly via `std.os.Libc` without nested striping
/// or per-read pool blocking-hook transitions, reusing `buf` (grown to `STRIPE_CHUNK` for files
/// larger than `READ_CHUNK`). On Linux, pins `path` with `O_PATH`, checks `fstat` for a regular
/// file, and reopens `/proc/self/fd/<pin>` with `O_RDONLY | O_NONBLOCK` so a swapped FIFO never
/// wakes a waiting writer; non-regular targets and any pin, fstat, or reopen error return `.None`.
pub(crate) fn count_file_bytes_batch(
    path: &[u8],
    w: Wants,
    enc: Encoding,
    buf: &mut Bytes,
) -> Option<Result<Counts, IoKind>> {
    if !supports_file_batch(target_os()) {
        return None;
    }
    let Ok(pin) = open_read_flags(path, LINUX_O_PATH) else {
        return None;
    };
    let Ok(st) = pin.fstat() else {
        rt::os::close_quiet(pin);
        return None;
    };
    let meta: Stat = rt::sys::stat_meta(st);
    if !matches!(meta.kind, FileKind::File) {
        rt::os::close_quiet(pin);
        return None;
    }
    // Reopen the pinned regular inode and close `pin` before reading. Defer any reopen error
    // (lease EAGAIN, EMFILE/ENFILE, missing/restricted /proc, mode-000 EACCES) to serial retry.
    let pin_raw: i32 = pin.raw;
    buf.clear();
    rt::push_bytes(buf, b"/proc/self/fd/");
    rt::bytes::bytes_::push_u64(buf, pin_raw as u64);
    let reopened = open_read_flags(buf, rt::os::O_RDONLY | rt::os::O_NONBLOCK);
    rt::os::close_quiet(pin);
    let Ok(fd) = reopened else {
        return None;
    };
    let _fd_guard = Scoped::new(fd, rt::os::close_quiet);
    let want_cap: u64 = if meta.len > READ_CHUNK {
        STRIPE_CHUNK
    } else {
        READ_CHUNK
    };
    if (buf.capacity() as u64) < want_cap {
        *buf = Bytes::with_capacity(want_cap as usize);
    }
    count_batch_fd(fd, w, enc, buf)
}

/// Reads `fd` (reopened with `O_NONBLOCK` solely to avoid blocking on open) to EOF into `buf`.
/// Defers to serial blocking retry (`.None`) on `WouldBlock` before any byte is read; once bytes
/// are consumed, clears `O_NONBLOCK` once and retries so non-seekable streams keep prior bytes.
pub(crate) fn count_batch_fd(
    fd: Fd,
    w: Wants,
    enc: Encoding,
    buf: &mut Bytes,
) -> Option<Result<Counts, IoKind>> {
    let mut c: Counts = Counts::new(enc);
    let mut cleared_nonblock: bool = false;
    loop {
        buf.clear();
        let got: u64 = match rt::bytes::bytes_::read_from_fd(buf, fd, rt::sys::READ_SPARE) {
            Ok(n) => n,
            Err(e) => {
                let kind: IoKind = rt::sys::io_of(e.code, "").kind;
                if matches!(kind, IoKind::WouldBlock) {
                    if c.bytes == 0 {
                        return None;
                    }
                    if !cleared_nonblock {
                        cleared_nonblock = true;
                        match rt::os::fcntl_nonblocking(fd.raw, false) {
                            Ok(_) => continue,
                            Err(fe) => return Some(Err(rt::sys::io_of(fe.code, "").kind)),
                        }
                    }
                }
                return Some(Err(kind));
            }
        };
        if got == 0 {
            break;
        }
        scan(&mut c, buf, w);
    }
    Some(Ok(finish(&mut c, w)))
}

/// Counts `inputs` (pre-statted non-stdin regular files) concurrently across up to `workers`
/// persistent `slots` via dynamic atomic claiming, returning outcomes in exact input order.
/// Entries left `.None` must be retried serially after the batch drains.
pub(crate) fn count_file_batch(
    inputs: &[Input],
    w: Wants,
    enc: Encoding,
    workers: u64,
    slots: &mut Vec<FileWorkerSlot>,
) -> Vec<Option<Result<Counts, IoKind>>> {
    let n: u64 = inputs.len() as u64;
    let mut ordered: Vec<Option<Result<Counts, IoKind>>> = Vec::with_capacity(n as usize);
    for _i in 0u64..n {
        ordered.push(None);
    }
    let active: u64 = workers.min(MAX_STRIPES).min(n);
    if active == 0 || !supports_file_batch(target_os()) {
        return ordered;
    }
    while (slots.len() as u64) < active {
        slots.push(FileWorkerSlot {
            buf: Bytes::new(),
            out: Vec::new(),
        });
    }
    for k in 0u64..active {
        slots[k as usize].out.clear();
    }
    let next: Atomic<u64> = rt::Atomic::<u64>::new(0);
    let slice = &mut slots[..active as usize];
    rt::tasks::par_for_chunks_mut::<FileWorkerSlot>(slice, 1, |_wi, slot| {
        loop {
            let idx: u64 = next.fetch_add(1, rt::sync::Ordering::Relaxed);
            if idx >= n {
                break;
            }
            let got = count_file_bytes_batch(
                inputs[idx as usize].path.view_of(),
                w,
                enc,
                &mut slot[0].buf,
            );
            if let Some(outcome) = got {
                slot[0].out.push(IndexedFile { idx, outcome });
            }
        }
    });
    for k in 0u64..active {
        while !slots[k as usize].out.is_empty() {
            let popped = slots[k as usize].out.pop().ok_or(NotFound {});
            if let Ok(item) = popped {
                let idx: u64 = item.idx;
                if idx < n {
                    ordered[idx as usize] = Some(item.outcome);
                }
            }
        }
    }
    ordered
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

/// Whether `Source.Stdin` reads strictly through `std.sys.Stdio` (`.Service`) or may inspect and
/// seek OS descriptor 0 directly (`.NativeFd`, only from `main` where `SystemStdio` owns fd 0).
#[derive(Clone, Copy, Debug)]
pub(crate) enum StdinMode {
    Service,
    NativeFd,
}

/// Attempts OS descriptor 0 fast paths (`SEEK_END` for `stat_sized`, or parallel positioned-read
/// striping when at least `STRIPE_MIN` bytes remain) strictly when `stdin_mode` is `.NativeFd`.
pub(crate) fn try_native_stdin(
    w: Wants,
    enc: Encoding,
    known: Sized,
    known_checked: bool,
    stdin_mode: StdinMode,
) -> Option<Counts> {
    if !matches!(stdin_mode, StdinMode::NativeFd) {
        return None;
    }
    if stat_sized(w, enc) {
        if known.regular && known.rest > 0 {
            if let Some(rest) = rest_to_end(0) {
                let mut c: Counts = Counts::new(enc);
                return Some(sized_counts(&mut c, rest));
            }
        }
        return None;
    }
    let may_stripe: bool = if known_checked || known.statted {
        known.regular && known.rest >= STRIPE_MIN
    } else {
        true
    };
    if may_stripe {
        return count_seekable_fd_parallel(0, w, enc);
    }
    None
}

/// Counts `src` through caller-owned `buf` (allocated lazily to `READ_CHUNK` only when reading);
/// the descriptor closes on every path. When `known_checked` is true, `known` is trusted to skip
/// the open-fd `fstat` before checking the striped fast path on small files. `Source.Stdin` always
/// reads through `std.sys.Stdio` without touching OS descriptor 0.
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
/// non-empty regular file answers from its size and reads nothing; `Source.Stdin` always reads
/// through `std.sys.Stdio` (only `main` enables the native descriptor 0 seek and stripe paths).
pub fn count_source(
    src: &Source,
    w: Wants,
    enc: Encoding,
    known: Sized,
) -> Result<Counts, IoError> {
    let mut buf: Bytes = Bytes::new();
    count_source_buf(src, w, enc, known, false, &mut buf)
}
