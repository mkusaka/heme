//! Translated from `std.types`.
use crate::*;
use std::sync::{Arc, Mutex};

// std/cli/lib.blood
/// An opaque id for one field of one command in a [[cli.Spec]].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArgId {
    pub id: u32,
}
rt::shown_piece!(ArgId);
impl std::fmt::Display for ArgId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ArgId {{ id: {} }}", self.id)
    }
}
impl rt::Hash for ArgId {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.id)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/cli/lib.blood
/// Runtime form of the v2 `@cli.Command(...)` keys that are not spellings: the matcher reads
/// them from [[cli.Arg.opts]]. Every field is empty/false unless the attribute said otherwise.
#[derive(Clone, Debug)]
pub struct ArgOptions {
    /// Optional-value switch text (`--verify` reads this, `--verify=x` reads `"x"`).
    pub default_missing: Str,
    /// Split every value token on this text before reading it.
    pub delimiter: Str,
    /// Exact negation tokens (`-N`, `--no-line-number`), without the leading dashes removed.
    pub negate: Vec<Str>,
    /// Tokens this flag expands to where it is hit.
    pub expand: Vec<Str>,
    /// A positional accepts hyphen-leading tokens no option claims.
    pub allow_hyphen_values: bool,
    /// A positional accepts ASCII hyphen-leading tokens whose second byte is not an ASCII letter
    /// or `-` (such as `-1`, `-.a`, `-$x`), while still rejecting unknown `-z` / `--foo` flags.
    pub allow_non_letter_hyphens: bool,
    /// A repeated positional stops option scanning at its first operand without marking later
    /// operands `after_double_dash` (only a literal `--` does).
    pub trailing_var_arg: bool,
    /// `cli.prescan` records this argument.
    pub prescan: bool,
    /// Presence skips the missing-argument checks.
    pub early_exit: bool,
    /// Sibling fields this argument requires when hit.
    pub require: Vec<Str>,
    /// Sibling fields this argument cannot be combined with.
    pub conflicts: Vec<Str>,
    /// Environment fallback variable (sampled into [[cli.Matches.env_vals]]).
    pub env: Str,
    /// Preserves raw OS-byte tokens in [[cli.matches_bytes]] on POSIX without UTF-8 validation
    /// (set automatically for [[std.path.OsPath]] and [[cli.RawOperand]] fields).
    pub raw_bytes: bool,
    /// Preserves raw OS bytes on the second token of a 2-arity `(str, std.path.OsPath)` option
    /// on POSIX while still validating the first token (`str`) as strict UTF-8.
    pub raw_pair_value: bool,
}

// std/cli/lib.blood
/// What role an argument plays on a command. Illegal combinations (such as a positional with
/// `short`/`long`/`count`/`negatable`/`arity`, a count flag with `last_wins`/`negatable`/
/// `default`/`value_name`, or a flag with `arity`/`value_name`) cannot be constructed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgRole {
    Option {
        short: Str,
        long: Str,
        aliases: Vec<Str>,
        last_wins: bool,
        arity: u8,
        value_name: Str,
        default: Option<Str>,
    },
    Flag {
        short: Str,
        long: Str,
        aliases: Vec<Str>,
        negatable: bool,
        default: Option<Str>,
    },
    Count {
        short: Str,
        long: Str,
        aliases: Vec<Str>,
    },
    Positional {
        value_name: Str,
        default: Option<Str>,
    },
}
rt::shown_piece!(ArgRole);
impl std::fmt::Display for ArgRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArgRole::Option {
                short: v0,
                long: v1,
                aliases: v2,
                last_wins: v3,
                arity: v4,
                value_name: v5,
                default: v6,
            } => write!(
                f,
                "ArgRole.Option {{ short: {}, long: {}, aliases: {}, last_wins: {}, arity: {}, value_name: {}, default: {} }}",
                v0,
                v1,
                rt::Shown(v2),
                v3,
                v4,
                v5,
                rt::Shown(v6)
            ),
            ArgRole::Flag {
                short: v0,
                long: v1,
                aliases: v2,
                negatable: v3,
                default: v4,
            } => write!(
                f,
                "ArgRole.Flag {{ short: {}, long: {}, aliases: {}, negatable: {}, default: {} }}",
                v0,
                v1,
                rt::Shown(v2),
                v3,
                rt::Shown(v4)
            ),
            ArgRole::Count {
                short: v0,
                long: v1,
                aliases: v2,
            } => write!(
                f,
                "ArgRole.Count {{ short: {}, long: {}, aliases: {} }}",
                v0,
                v1,
                rt::Shown(v2)
            ),
            ArgRole::Positional {
                value_name: v0,
                default: v1,
            } => write!(
                f,
                "ArgRole.Positional {{ value_name: {}, default: {} }}",
                v0,
                rt::Shown(v1)
            ),
        }
    }
}

// std/sys/fs.blood
/// Linear handle to an exclusive sibling staging file (`.<leaf>.heme-tmp-<pid>-<n>`) created
/// through [[std.sys.Fs]]. Write chunks with [[write_all]] (or inspect/chmod via [[borrow_fd]]),
/// then publish atomically with [[commit]], [[commit_durable]], or [[commit_durable_staged]], or
/// discard with [[abort]]. Any failure before `rename` succeeds closes the descriptor and removes
/// the temp file, leaving any existing target intact. A failed parent-directory flush after
/// `rename` leaves the new file in place.
///
/// Path-based calls go through the `OsPath` operations of [[std.sys.Fs]] even when opened with
/// [[std.sys.AtomicFile.create]]: [[std.sys.Fs.open_mode_os]], [[std.sys.Fs.rename_os]],
/// [[std.sys.Fs.remove_os]] (on cleanup), [[std.sys.Fs.stat_os]] (when `path` ends with a
/// separator), and [[std.sys.Fs.sync_dir_os]] (on durable commits), not `open`, `rename`,
/// `remove`, or `stat`. A wrapping `Fs` layer must override those `*_os` operations to intercept
/// them.
#[derive(Debug)]
pub struct AtomicFile {
    pub fd: Fd,
    pub tmp: OsPath,
    pub target: OsPath,
    pub dir: OsPath,
    pub shown: Str,
}

// std/os.blood
/// What one attempt at a syscall the kernel can interrupt answered: `Done` with the call's value,
/// `Again` when a signal interrupted it before it did anything, or `Err` with the `errno` any other
/// failure left.
#[derive(Clone, Copy, Debug)]
pub enum Attempt<T> {
    Done(T),
    Again,
    Err(i32),
}

// std/cli/lib.blood
/// Argument metadata passed to [[cli.arg]]: its [[cli.ArgRole]], its help line, and the matcher
/// keys [[cli.ArgOptions]] carries.
#[derive(Clone, Debug)]
pub struct Attrs {
    pub role: ArgRole,
    pub help: Str,
    pub opts: ArgOptions,
    /// Section heading the argument is listed under (`""` = `Arguments` / `Options`).
    pub section: Str,
    /// Omitted from `-h` and `--help`, shown by `--help-all` and `man`.
    pub hidden: bool,
    /// Whether `-h` lists the argument at all (`false` defers its row to `--help`).
    pub short_help: bool,
    /// What a shell should offer as the value (`""` uses the type's `choices()`).
    pub complete: Str,
    /// The spellings the value type accepts, which help lists and completions offer.
    pub choices: Vec<Str>,
}

// std/json.blood
/// Why `from_json` stopped: at byte `at` it wanted a value of type `expected` (a type name,
/// or the punctuation it wanted) and found `found`. `field` is the innermost field being read,
/// or `Option.None` outside any record. `End` means input ended between tokens or inside a
/// valid RFC 8259 token prefix in a value or string-key position. For a prefix, `at` points
/// to its start. Only token syntax matters: `decode<i64>("\"x")` also reports `End`,
/// `get_str_bytes` applies the same strict UTF-8 prefix check, and `Surrogates.Reject`
/// reports `Other` for unpaired-surrogate prefixes (such as `"\uDC` or `"\uD800x`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bad {
    pub at: u64,
    pub field: Option<Str>,
    pub expected: Str,
    pub found: rt::json::Token,
}
rt::shown_piece!(Bad);
impl std::fmt::Display for Bad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Bad {{ at: {}, field: {}, expected: {}, found: {} }}",
            self.at,
            rt::Shown(&self.field),
            self.expected,
            rt::Shown(&self.found)
        )
    }
}

// std/enc.blood
#[derive(Clone, Copy, Debug)]
pub enum Base64 {
    Standard,
    StandardNoPad,
    Url,
    UrlNoPad,
}

// std/enc.blood
/// Padding and trailing-bit policy for base64 decoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base64Mode {
    /// Enforce the alphabet's RFC 4648 padding rules and require unused trailing bits to be zero.
    Strict,
    /// Stop at the first `=` without requiring padding, and ignore non-zero unused trailing bits.
    /// Before it, whitespace and other characters outside the alphabet still fail `Malformed`.
    Lenient,
}
rt::shown_piece!(Base64Mode);
impl std::fmt::Display for Base64Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Base64Mode::Strict => f.write_str("Base64Mode.Strict"),
            Base64Mode::Lenient => f.write_str("Base64Mode.Lenient"),
        }
    }
}

// std/bigint.blood
/// A signed integer `(-1)^neg * sum(limbs[i] * 2^(64*i))`, always canonical.
#[derive(Clone, Debug)]
pub struct BigInt {
    pub neg: bool,
    pub limbs: Vec<u64>,
}

impl PartialEq for BigInt {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        let n: u64 = self.limbs.len() as u64;
        if self.neg != other.neg || n != other.limbs.len() as u64 {
            return false;
        }
        if n == 0 {
            return true;
        }
        let as_ = &self.limbs[..];
        let bs_ = &other.limbs[..];
        if as_[0] != bs_[0] || as_[(n - 1) as usize] != bs_[(n - 1) as usize] {
            return false;
        }
        if n <= 2 {
            return true;
        }
        rt::bigint::slices_eq_u64(as_, bs_)
    }
}
impl Eq for BigInt {}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for BigInt {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.neg != other.neg {
            if self.neg {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        } else if self.neg {
            match rt::bigint::big_cmp_mag(self, other) {
                Ordering::Less => Ordering::Greater,
                Ordering::Equal => Ordering::Equal,
                Ordering::Greater => Ordering::Less,
            }
        } else {
            rt::bigint::big_cmp_mag(self, other)
        }
    }
}

/// FNV-1a over the canonical sign byte and least-significant-first `u64` limbs (changed from `u32`
/// limbs; equal values always share a hash, while numeric digests depend on the limb width). Don't
/// store the hash: it can change between releases.
impl rt::Hash for BigInt {
    fn hash(&self) -> u64 {
        let tag: u64 = if self.neg { 1 } else { 0 };
        let mut h: u64 = rt::hash::FNV_BASIS;
        h = (h ^ tag).wrapping_mul(rt::hash::FNV_PRIME);
        let mut i: u64 = 0;
        while i < self.limbs.len() as u64 {
            h = (h ^ self.limbs[i as usize]).wrapping_mul(rt::hash::FNV_PRIME);
            i += 1;
        }
        h
    }
}

rt::shown_piece!(BigInt);
impl std::fmt::Display for BigInt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        s.push_str(&self.to_str());
        f.write_str(&s)
    }
}

impl Default for BigInt {
    fn default() -> BigInt {
        rt::BigInt::zero()
    }
}

// std/heap/binary_heap.blood
/// A priority queue implemented as an implicit 4-ary max-heap backed by `Vec<T>`.
///
/// The greatest element according to [[std.Ord]] stays at index `0` and is inspected in `O(1)`
/// via [[std.BinaryHeap.peek_view]] or [[std.BinaryHeap.peek_cloned]]. For a min-heap, store
/// [[std.Reverse]] values (`std.BinaryHeap<std.Reverse<T>>`).
///
/// - Elements are stored densely with no `Option<T>`, `Copy`, `Clone`, `Default`, or `Storable`
///   bound on the struct or core mutators; structural `.clone()` follows `Vec<T>` directly when
///   `T: Clone`.
/// - `push`, `pop`, and `replace_top` shift elements along a single root-to-leaf path of height
///   at most `ceil(log4 n)` (for `n >= 1`) with one move per level (no redundant swaps and no element clones).
/// - `cap` tracks the logical capacity in elements (`0` when empty and unreserved, otherwise
///   rounded with `std.rt.buf_cap` on growth, or initialized to `xs.len()` by
///   [[std.BinaryHeap.from_vec]], leaving any spare capacity in `xs` untracked). Pushing
///   up to `capacity()` on an uncloned heap performs zero allocations.
#[derive(Clone, Debug)]
pub struct BinaryHeap<T> {
    pub data: Vec<T>,
    pub cap: u64,
}

/// An empty heap, so `@derive(std.Default)` accepts a `BinaryHeap<T>` field without extra bounds.
impl<T> Default for BinaryHeap<T> {
    fn default() -> BinaryHeap<T> {
        rt::BinaryHeap::new()
    }
}

// std/os/fd/dir.blood
/// Non-owning borrow of an open OS directory descriptor (`DirFd`), so non-consuming `*at(2)`
/// operations and directory queries can be shared across scoped `fork` / `PoolTasks` workers
/// without round-tripping raw `i32` descriptors through `DirFd.from_raw` / `DirFd.into_raw`.
///
/// Wraps `priv inner: std.os.BorrowedFd` so code outside `std.os` cannot forge arbitrary
/// descriptor numbers. Because its sole field is [[std.os.BorrowedFd]], it inherits scoped
/// borrow-origin tracking (`from { d }` on [[std.os.DirFd.borrow_dir]]), is not `Storable`, and
/// carries the `ScopeBound` crossing rule (`Shareable` and capturable across scoped `fork`
/// blocks, not `Portable`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BorrowedDirFd {
    pub inner: BorrowedFd,
}
rt::shown_piece!(BorrowedDirFd);
impl std::fmt::Display for BorrowedDirFd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BorrowedDirFd {{ inner: {} }}", rt::Shown(&self.inner))
    }
}

// std/bytes/set.blood
/// A precomputed 256-bit byte set with 16-byte nibble lookup tables (`lo_lut`, `hi_lut`) for
/// `std.simd` `swizzle` (`vpshufb` / `tbl1` / `i8x16.swizzle`) character-class scanning.
///
/// Any ASCII subset (at most 8 high-nibble rows) and any full-byte set whose non-zero high-nibble
/// rows or low-nibble columns partition into at most 8 equivalence classes automatically takes
/// [[std.bytes.ByteSetMode.NibbleLut]]; arbitrary >8-class byte sets fall back cleanly to
/// [[std.bytes.ByteSetMode.Bitmap]].
#[derive(Clone, Copy, Debug)]
pub struct ByteSet {
    pub bitmap: [u64; 4],
    pub lo_lut: [u8; 16],
    pub hi_lut: [u8; 16],
    pub mode: ByteSetMode,
    pub has_exact_lo: bool,
    pub b0: u8,
    pub b1: u8,
}

impl PartialEq for ByteSet {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.bitmap[0] == other.bitmap[0]
            && self.bitmap[1] == other.bitmap[1]
            && self.bitmap[2] == other.bitmap[2]
            && self.bitmap[3] == other.bitmap[3]
    }
}
impl Eq for ByteSet {}

// std/bytes/set.blood
/// Fast-path scan strategy derived automatically from a [[std.bytes.ByteSet]]'s 256-bit bitmap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ByteSetMode {
    Empty,
    Single,
    Dual,
    NibbleLut,
    Bitmap,
}
rt::shown_piece!(ByteSetMode);
impl std::fmt::Display for ByteSetMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ByteSetMode::Empty => f.write_str("ByteSetMode.Empty"),
            ByteSetMode::Single => f.write_str("ByteSetMode.Single"),
            ByteSetMode::Dual => f.write_str("ByteSetMode.Dual"),
            ByteSetMode::NibbleLut => f.write_str("ByteSetMode.NibbleLut"),
            ByteSetMode::Bitmap => f.write_str("ByteSetMode.Bitmap"),
        }
    }
}

// std/sys/process/spawn.blood
/// A finished run whose captured stdout is exactly the bytes the child wrote: no UTF-8 decoding
/// stands between a tool's binary output and its caller, which `Output`'s `str` fields cannot promise.
#[derive(Clone, Debug)]
pub struct BytesOutput {
    pub status: Exit,
    pub stdout: Vec<u8>,
    /// The child's stderr, byte for byte: a caller that forwards output (a finder's `-x`) hands
    /// the child's own bytes on, never a UTF-8 decode of them.
    pub stderr: Vec<u8>,
    /// The child wrote more than the capture limit, so this run stopped reading, killed it, and
    /// kept only the bytes inside the limit.
    pub truncated: bool,
    pub timed_out: bool,
    pub elapsed_ms: u64,
    /// The command could not start at all, so this slot never ran: another child in the same wave
    /// still finishes and answers its own bytes, and a caller forwarding output reports this one.
    pub spawn: Option<IoError>,
}

// std/perf.blood
/// Output buffer for POSIX `getloadavg(3)` (three `double` load averages: 1m, 5m, 15m).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct CLoadAvg {
    pub vals: [f64; 3],
}

// std/ffi/types.blood
/// C nfds_t: unsigned descriptor count for `poll(2)` (8 bytes on Linux, 4 on Darwin/Windows).
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct CNfds {
    pub bits: i64,
}

// std/perf.blood
/// `struct rusage` (`144` bytes on LP64 Linux and macOS); words 0..3 hold `ru_utime`/`ru_stime`, word 4 is `ru_maxrss`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct CRusage {
    pub words: [i64; 18],
}

// std/sys/fs/stat.blood
/// `struct stat` as `std.sys.FsSys.lstat` fills it, kept as words because the field layout
/// differs by OS (144 bytes on arm64 macOS, x86_64 Linux, and wasm32-wasi); `std.sys.stat_*` read
/// it at the build target's offsets.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct CStat {
    pub words: [i64; 18],
}

// std/ffi/cstr.blood
/// Non-null NUL-terminated `const char *`; crosses `extern service` and `@export` as `ptr`.
#[derive(Clone, Copy, Debug)]
pub enum CStr {
    Raw(u64),
}

// std/enc.blood
/// Which letters the hex digits above 9 take.
#[derive(Clone, Copy, Debug)]
pub enum Case {
    Lower,
    Upper,
}

// std/unicode.blood
/// Where a grapheme cluster ends and how many terminal cells it takes.
#[derive(Clone, Copy, Debug)]
pub struct Cluster {
    pub end: u64,
    pub width: u64,
}

// std/cli/lib.blood
/// An opaque id for a command in a [[cli.Spec]] (the root is [[cli.ROOT_CMD]]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CmdId {
    pub id: u32,
}
rt::shown_piece!(CmdId);
impl std::fmt::Display for CmdId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CmdId {{ id: {} }}", self.id)
    }
}
impl rt::Hash for CmdId {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.id)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/sys/color.blood
/// When output is painted with ANSI color: never, always, or auto (a terminal, honoring
/// `NO_COLOR`, `FORCE_COLOR`, and `CLICOLOR_FORCE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    Never,
    Always,
    Auto,
}
rt::shown_piece!(ColorMode);
impl std::fmt::Display for ColorMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ColorMode::Never => f.write_str("ColorMode.Never"),
            ColorMode::Always => f.write_str("ColorMode.Always"),
            ColorMode::Auto => f.write_str("ColorMode.Auto"),
        }
    }
}

// std/sys.blood
/// A child process to run (`std.sys.Process.run`): `program`, which `SystemProcess` looks up on
/// `PATH` when it's a bare name; its `args` (not including `program`); its working directory `cwd`
/// (the current directory when empty); where its `stdout` and `stderr` go (`Stream.Capture` from
/// `std.sys.command`); and its run budget `timeout_ns`: a child still running past it is killed and
/// the run fails `IoError` (`TimedOut`, naming `program`), losing the output it wrote so far. `0`,
/// the default, means no budget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub program: Str,
    pub args: Vec<Str>,
    pub cwd: Str,
    /// `.None` inherits this process's environment. POSIX copies it as text and leaves out the
    /// variables that carry Blood's profiling channel. `.Some(entries)` replaces all of it with
    /// `KEY=VALUE` strings, and fails `IoKind.Invalid` on a missing `=`, an empty key or a NUL.
    pub env: Option<Vec<Str>>,
    pub stdout: Stream,
    pub stderr: Stream,
    pub timeout_ns: u64,
    /// Optional raw Windows `CreateProcessW` argument tail appended verbatim after the quoted
    /// `program` name without MSVCRT `\"` escaping (used for `cmd.exe /d /s /c "<raw>"`).
    pub raw_win_args: Option<Str>,
}

// std/sys/fs.blood
/// The knobs [[std.sys.Fs.copy_file_with]] takes: what to do with a target already there, and
/// which permission bits the copy lands with. `CopyOptions {}` is a replacing copy that keeps the
/// source's permission bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyOptions {
    pub overwrite: CopyOverwrite,
    pub mode: CopyMode,
}

// std/os/poll.blood
/// The CPU a host runs: the kernel records std reads differ between them. Linux packs
/// `struct epoll_event` to 12 bytes on x86_64 and pads it to 16 with `data` at byte 8 on
/// aarch64, and puts `struct stat`'s `st_mode` at byte 24 on x86_64 and byte 16 on aarch64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuArch {
    X86_64,
    Aarch64,
}

// std/os/poll.blood
/// Darwin `struct sigaction` (`16` bytes, 8-aligned): `sa_handler` at 0, `sa_mask` (`sigset_t`
/// = `u32`) at 8, and `sa_flags` (`i32`) at 12.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct DarwinSigaction {
    pub handler: u64,
    pub mask: u32,
    pub flags: i32,
}

// std/time.blood
/// A calendar date, ordered chronologically (`year`, `month`, `day`) and shown as ISO 8601
/// `YYYY-MM-DD`. Build one with `std.time.date`, which checks the day against the month.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}
impl rt::Hash for Date {
    fn hash(&self) -> u64 {
        (((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.year))
            .wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.month))
        .wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.day))
        .wrapping_mul(0x0000_0100_0000_01b3)
    }
}

rt::shown_piece!(Date);
/// Formats `x` as ISO 8601 `YYYY-MM-DD` (matching [[std.time.format_date]]).
impl std::fmt::Display for Date {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        rt::time::push_date(&mut s, *self);
        f.write_str(&s)
    }
}

// std/time.blood
/// A civil date and time with no time-zone offset, ordered chronologically (`date`, then `time`)
/// and shown as ISO 8601 `YYYY-MM-DDTHH:MM:SS` (with trimmed `.frac` when `time.nano > 0`; use
/// [[std.time.format_datetime_utc]] to append `Z` for UTC).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTime {
    pub date: Date,
    pub time: TimeOfDay,
}
impl rt::Hash for DateTime {
    fn hash(&self) -> u64 {
        ((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.date))
            .wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.time))
        .wrapping_mul(0x0000_0100_0000_01b3)
    }
}

rt::shown_piece!(DateTime);
/// Formats `x` as civil ISO 8601 `YYYY-MM-DDTHH:MM:SS` (with trimmed `.frac` when `x.time.nano > 0`,
/// and no time-zone suffix; use [[std.time.format_datetime_utc]] to append `Z` for UTC).
impl std::fmt::Display for DateTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        let mut buf: [u8; 40] = [0u8; 40];
        let end: u64 = rt::write_datetime_into(&mut buf, 0, *self);
        if end <= 23 {
            s.push_str(rt::raw_str_view(&buf[..end as usize]));
        } else {
            s.push_str(rt::raw_str_view(&buf[..23]));
            s.push_str(rt::raw_str_view(&buf[23..end as usize]));
        }
        f.write_str(&s)
    }
}

// std/text/utf8.blood
#[derive(Clone, Copy, Debug)]
pub struct Decoded {
    pub c: u32,
    pub len: u64,
}

// std/os/fd/dirent.blood
/// Streaming zero-allocation cursor over raw `getdents64` / `__getdirentries64` chunks read into a
/// caller-owned `std.bytes.Bytes` scratch buffer. Skips `.` and `..`, validates record framing and
/// trailing NUL bytes, and supports arbitrary non-UTF-8 entry names.
#[derive(Clone, Copy, Debug)]
pub struct DirCursor {
    pub seek: i64,
    pub filled: u64,
    pub at: u64,
    pub layout: DirentLayout,
}

// std/sys/fs.blood
/// One entry in a directory listing (`std.sys.Fs.list`): its leaf `name`, kind, and OS hidden
/// flag (`FILE_ATTRIBUTE_HIDDEN` on Windows; `false` on POSIX/virtual layers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntry {
    pub name: Str,
    pub kind: FileKind,
    pub hidden: bool,
}
rt::shown_piece!(DirEntry);
impl std::fmt::Display for DirEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "DirEntry {{ name: {}, kind: {}, hidden: {} }}",
            self.name,
            rt::Shown(&self.kind),
            self.hidden
        )
    }
}

// std/os/fd/dir.blood
/// An owned OS directory descriptor opened `O_RDONLY | O_DIRECTORY | O_CLOEXEC`. `linear`, so
/// forgetting `std.os.DirFd.close(move dir)` (or `close_quiet`) is a check error. Relative `*at`
/// operations borrow `dir` without reading or moving any directory cursor; `list_dir`,
/// `list_dir_into`, and `DirCursor` read sequentially from the descriptor's current cursor.
#[derive(Debug)]
pub struct DirFd {
    pub raw: i32,
}

// std/sys/fs/stat.blood
/// One directory listing as [[std.os.list_dir_lossless]] answers it: the entries whose names a
/// `str` spells, and the raw bytes of every name it cannot.
#[derive(Clone, Debug)]
pub struct DirListing {
    pub entries: Vec<DirEntry>,
    pub invalid: Vec<Vec<u8>>,
}

// std/os/fd/pin_pool.blood
// ============================================================================
// Bounded reference-counted parent-`DirFd` pin pool (`DirPinPool` + `DirPin`)
// ============================================================================
/// Generation- and pool-checked token referencing one pinned parent `DirFd` inside its owning
/// `DirPinPool`. Never exposes a raw `i32` descriptor outside `std.os`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirPin {
    pub pool_id: u64,
    pub slot: u32,
    pub gen_: u32,
}
rt::shown_piece!(DirPin);
impl std::fmt::Display for DirPin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "DirPin {{ pool_id: {}, slot: {}, gen: {} }}",
            self.pool_id, self.slot, self.gen_
        )
    }
}

// std/os/fd/pin_pool.blood
/// Per-worker bounded pool of reference-counted open parent directory descriptors (`linear` so all
/// held descriptors must be closed via `DirPinPool.close(move pool)`).
#[derive(Debug)]
pub struct DirPinPool {
    pub cell: rt::sync::Mutex<DirPinInner>,
}

// std/num.blood
/// The error `checked_div` and `checked_rem` fail with when the divisor is zero.
#[derive(Clone, Copy, Debug)]
pub struct DivByZero {}

// std/sys/fs/tree.blood
/// Replacing a file. One path for every save: a new temp file beside the target, opened
/// with `O_EXCL` under a name no other process or call shares, then `rename`d over it, so a
/// reader sees the old bytes or the new ones and never a mix.
///
/// How much `std.os.replace_file` does to keep a save across a crash or power loss.
#[derive(Clone, Copy, Debug)]
pub enum Durability {
    /// The default: flush the new file (`std.os.sync`) before the `rename` and its directory
    /// after it, so a save that returned survives a power loss.
    Synced,
    /// Only atomic: a crash can lose a save that returned, or keep an empty or partial file
    /// on file systems that reorder the `rename` ahead of the data. For benchmarks.
    RenameOnly,
}

// std/time.blood
/// A span of time in nanoseconds; negative is earlier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Duration {
    pub ns: i64,
}
rt::shown_piece!(Duration);
impl std::fmt::Display for Duration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Duration {{ ns: {} }}", self.ns)
    }
}
impl rt::Hash for Duration {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.ns)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/sys/env.blood
/// How environment variable names compare for equality.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvCase {
    /// Exact byte-for-byte comparison (POSIX).
    Exact,
    /// ASCII `A..Z` case-insensitive comparison, matching Windows snapshot lookups.
    AsciiFold,
}

// std/sys/env.blood
/// One raw `(key, value)` environment entry split once at `=`.
#[derive(Clone, Debug)]
pub struct EnvEntryBytes {
    pub key: Bytes,
    pub value: Bytes,
}

impl PartialEq for EnvEntryBytes {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        rt::bytes::eq(&self.key, &other.key) && rt::bytes::eq(&self.value, &other.value)
    }
}
impl Eq for EnvEntryBytes {}

// std/sys/env.blood
/// An immutable, ordered collection of validated environment entries paired with its `EnvCase`.
///
/// Read lookups borrow the map; key matching never allocates, and a hit returns an owned copy of
/// the value. `set`, `unset`, and `apply` consume the map and return the updated one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvMap {
    pub case_mode: EnvCase,
    pub entries: Vec<EnvEntryBytes>,
}

// std/sys/env.blood
/// An ordered list of validated `Set` and `Unset` updates applied to an `EnvMap` or layered over
/// an enclosing environment via [[std.sys.Env.Overlay]].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvPatch {
    pub ops: Vec<EnvPatchOp>,
}

// std/perf/epoch_lock.blood
/// One epoch of the lock in `dir`, held by `owner`. `release` gives it back.
#[derive(Debug)]
pub struct EpochLock {
    pub dir: Str,
    pub epoch: u64,
    pub owner: Str,
}

// std/perf/epoch_lock.blood
/// Setup shared by every owner of one lock directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EpochLockConfig {
    /// How long a held epoch may go without `renew` before another owner may reclaim it.
    pub stale_after_ns: u64,
}
rt::shown_piece!(EpochLockConfig);
impl std::fmt::Display for EpochLockConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "EpochLockConfig {{ stale_after_ns: {} }}",
            self.stale_after_ns
        )
    }
}

// std/perf/epoch_lock.blood
/// Whether an epoch is still held or was given back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EpochState {
    Held,
    Released,
}
rt::shown_piece!(EpochState);
impl std::fmt::Display for EpochState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EpochState::Held => f.write_str("EpochState.Held"),
            EpochState::Released => f.write_str("EpochState.Released"),
        }
    }
}

// std/cli/error.blood
/// How a usage error is written: clap's block, ripgrep's one line, or one JSON object for a
/// `--json` CLI. All three read the same [[cli.ParseError]], so a program that answers both
/// people and machines cannot word the same miss two ways.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorStyle {
    /// clap 4's block: `error: ..`, an indented `  tip: ..`, `Usage: ..`, then the `--help`
    /// hint, ending with one newline.
    Clap,
    /// One line for a POSIX filter: `<prefix>: unrecognized flag '--foo'`. An empty `prefix`
    /// writes the message alone, for a caller already inside its own prefix.
    Compact(Str),
    /// One JSON object on one line, every string escaped by `std.json`.
    Json,
}
rt::shown_piece!(ErrorStyle);
impl std::fmt::Display for ErrorStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorStyle::Clap => f.write_str("ErrorStyle.Clap"),
            ErrorStyle::Compact(v0) => write!(f, "ErrorStyle.Compact {{ prefix: {} }}", v0),
            ErrorStyle::Json => f.write_str("ErrorStyle.Json"),
        }
    }
}

// std/sys.blood
/// How a child process ended: the code it exited with, the signal that killed it, or `Unknown`
/// for the states `waitpid` reports and neither names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    Code(u8),
    Signal(u8),
    Unknown,
}

rt::shown_piece!(Exit);
impl std::fmt::Display for Exit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        match *self {
            Exit::Code(code) => {
                s.push_str("code(");
                rt::text::push_u64(&mut s, code as u64);
                s.push_str(")");
            }
            Exit::Signal(number) => {
                s.push_str("signal(");
                rt::text::push_u64(&mut s, number as u64);
                s.push_str(")");
            }
            Exit::Unknown => s.push_str("unknown"),
        }
        f.write_str(&s)
    }
}

// std/json/framer.blood
/// Result of one `Framer.feed`, `Framer.feed_eof`, or `Framer.finish` step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedResult {
    /// One complete, RFC 8259-validated top-level JSON value at `span`. Read its zero-copy `[u8]`
    /// bytes with `f.value(chunk, span)`. `consumed` is the number of bytes consumed from `chunk`
    /// (`0` when a buffered scalar is delimited by `chunk[0]`).
    Value { span: ValueSpan, consumed: u64 },
    /// All bytes of `chunk` were consumed without finishing a value; feed the next chunk or call
    /// `finish()` at end-of-stream.
    NeedMore,
    /// Stream rejected at total stream byte offset `at` with `reason`. Sticky until `reset()`.
    Invalid { at: u64, reason: FramerError },
    /// Clean end-of-stream (`finish()` or `eof = true` with no partial value pending).
    Eof,
}
rt::shown_piece!(FeedResult);
impl std::fmt::Display for FeedResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FeedResult::Value {
                span: v0,
                consumed: v1,
            } => write!(
                f,
                "FeedResult.Value {{ span: {}, consumed: {} }}",
                rt::Shown(v0),
                v1
            ),
            FeedResult::NeedMore => f.write_str("FeedResult.NeedMore"),
            FeedResult::Invalid { at: v0, reason: v1 } => write!(
                f,
                "FeedResult.Invalid {{ at: {}, reason: {} }}",
                v0,
                rt::Shown(v1)
            ),
            FeedResult::Eof => f.write_str("FeedResult.Eof"),
        }
    }
}

// std/sys/fs.blood
/// Identity while the file is open. POSIX uses (st_dev, st_ino); Windows uses the
/// complete volume serial and all 16 opaque bytes of FILE_ID_128.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileId {
    pub dev: u64,
    pub low: u64,
    pub high: u64,
}

// std/sys/fs.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    File,
    Dir,
    Symlink,
    Other,
}

rt::shown_piece!(FileKind);
impl std::fmt::Display for FileKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        let label: &str = match *self {
            FileKind::File => "file",
            FileKind::Dir => "dir",
            FileKind::Symlink => "symlink",
            FileKind::Other => "other",
        };
        s.push_str(label);
        f.write_str(&s)
    }
}

// std/sys/fs.blood
/// How [[std.sys.Fs.set_times]], [[std.sys.Fs.set_times_nofollow]], and [[std.sys.Fs.set_times_fd]]
/// update an access or modification timestamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTime {
    /// Leave the timestamp unchanged (`UTIME_OMIT` on POSIX).
    Omit,
    /// Set the timestamp to the filesystem's current time (`UTIME_NOW` on POSIX; a deterministic
    /// per-instance monotonic nanosecond tick starting at `1` on [[std.sys.MemFs]] and
    /// [[std.sys.SimFs]]).
    Now,
    /// Set the timestamp to `value` (nanoseconds since 1970-01-01T00:00:00Z).
    At(Timestamp),
}
rt::shown_piece!(FileTime);
impl std::fmt::Display for FileTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FileTime::Omit => f.write_str("FileTime.Omit"),
            FileTime::Now => f.write_str("FileTime.Now"),
            FileTime::At(v0) => write!(f, "FileTime.At {{ value: {} }}", rt::Shown(v0)),
        }
    }
}

// std/os/fd.blood
/// Access and modification timestamps (`const struct timespec times[2]`) for [[std.os.futimens]]
/// and [[std.os.utimensat]]. Set `nsec` to [[std.os.UTIME_NOW]] or [[std.os.UTIME_OMIT]] to stamp
/// the current time or leave a slot unchanged.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct FileTimes {
    pub access: Timespec,
    pub modified: Timespec,
}

// std/sys/fs/os.blood
/// An advisory lock ask: whole-file (`flock`) or non-blocking Open File Description byte-range
/// (`fcntl` `F_OFD_SETLK` / `F_OFD_GETLK`) operations.
#[derive(Clone, Copy, Debug)]
pub enum FlockMode {
    Shared,
    SharedNonBlocking,
    Exclusive,
    ExclusiveNonBlocking,
    RangeShared { start: u64, len: u64 },
    RangeExclusive { start: u64, len: u64 },
    RangeTestExclusive { start: u64, len: u64 },
    RangeUnlock { start: u64, len: u64 },
    Unlock,
}

// std/json/framer.blood
/// Incremental, resumable RFC 8259 JSON value framer over arbitrary byte chunks.
#[derive(Clone, Debug)]
pub struct Framer {
    pub state: rt::json::FrameState,
    pub stack_lo: u64,
    pub stack_hi: u64,
    pub stack_extra: Vec<u64>,
    pub depth: u64,
    pub max_depth: u64,
    pub max_value_bytes: Option<u64>,
    pub stream_off: u64,
    pub buf: Bytes,
    pub buf_dirty: bool,
    pub failed: Option<StickyErr>,
}

// std/json/framer.blood
/// Why `std.json.Framer` rejected a JSON stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramerError {
    /// Byte violates RFC 8259 syntax (invalid token, escape, UTF-8, or delimiter).
    Syntax,
    /// End-of-stream was reached inside an incomplete JSON value.
    Truncated,
    /// Container nesting exceeded `FramerOptions.max_depth`.
    MaxDepth,
    /// A single top-level JSON value exceeded `FramerOptions.max_value_bytes`.
    ValueTooLarge,
}
rt::shown_piece!(FramerError);
impl std::fmt::Display for FramerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FramerError::Syntax => f.write_str("FramerError.Syntax"),
            FramerError::Truncated => f.write_str("FramerError.Truncated"),
            FramerError::MaxDepth => f.write_str("FramerError.MaxDepth"),
            FramerError::ValueTooLarge => f.write_str("FramerError.ValueTooLarge"),
        }
    }
}

// std/json/framer.blood
/// Configuration for `std.json.Framer`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramerOptions {
    /// Maximum nested container depth (`{` / `[`). Defaults to `std.json.MAX_DEPTH` (`128`).
    pub max_depth: u64,
    /// Optional byte-length limit per top-level JSON value (excluding leading whitespace).
    /// `Option.None` allows arbitrarily large values.
    pub max_value_bytes: Option<u64>,
}
rt::shown_piece!(FramerOptions);
impl std::fmt::Display for FramerOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "FramerOptions {{ max_depth: {}, max_value_bytes: {} }}",
            self.max_depth,
            rt::Shown(&self.max_value_bytes)
        )
    }
}

// std/cli/lib.blood
/// A command's root header: its program name, about line, version text and after-help text.
/// `@derive(cli.Command)` populates it from type-level `@cli.Command(name: ..., about: ..., version: ..., after_help: ...)` (see [[cli.Command]] for fallback and root help-tier rules).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub name: Str,
    pub about: Str,
    pub version: Str,
    pub after_help: Str,
}
rt::shown_piece!(Header);
impl std::fmt::Display for Header {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Header {{ name: {}, about: {}, version: {}, after_help: {} }}",
            self.name, self.about, self.version, self.after_help
        )
    }
}

// std/cli/help.blood
/// Which tier of help to render: `-h` shows one line per argument, `--help` shows the full text,
/// and `--help-all` adds the arguments and subcommands marked hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpLevel {
    /// `-h`: the first paragraph, one line per row, nothing long-only or hidden.
    Short,
    /// `--help`: the full about text and every argument's full help.
    Long,
    /// `--help-all`: `Long` plus `hidden` arguments and subcommands.
    All,
}
rt::shown_piece!(HelpLevel);
impl std::fmt::Display for HelpLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HelpLevel::Short => f.write_str("HelpLevel.Short"),
            HelpLevel::Long => f.write_str("HelpLevel.Long"),
            HelpLevel::All => f.write_str("HelpLevel.All"),
        }
    }
}

// std/cli/spec.blood
/// One occurrence given on the command line: the argument's id ([[cli.Spec.field]] names its
/// field), its first value text (`None` for a bare flag), the exact spelling the user typed,
/// whether a positional appeared after `--`, any additional tokens consumed by a multi-arity
/// option (`arity > 1`), and whether it resets the field to its declared initializer (`--no-<option>`).
#[derive(Clone, Debug)]
pub struct Hit {
    pub arg: ArgId,
    pub text: Option<Str>,
    pub shown: Str,
    pub after_double_dash: bool,
    pub extra: Vec<Str>,
    pub reset: bool,
    pub arg_no: u64,
    pub raw: Option<Bytes>,
    pub raw_extra: Vec<Bytes>,
}

// std/bytes/ops.blood
/// A cursor over the offsets of one byte in a view, in order. Reads a 64-byte `mask64` at a time
/// and yields hits via `trailing_zeros`, so a step costs one hit, not one byte.
#[derive(Clone, Copy, Debug)]
pub struct Hits {
    pub c: u8,
    /// Where the block in `mask` starts.
    pub base: u64,
    /// That block's hits not given yet, a bit each.
    pub mask: u64,
    /// Where the next block starts.
    pub ahead: u64,
}

// std/perf.blood
/// Linear handle to user-space hardware performance counters.
/// Open once (`open`), sample cheaply (`read`), and release explicitly (`close(move hw)`).
/// Linux reads calling-thread counters atomically via a `PERF_FORMAT_GROUP` leader
/// (`perf_event_open` with `pid = 0`); macOS reads unprivileged **process-wide** instructions and
/// cycles via `proc_pid_rusage(getpid(), RUSAGE_INFO_V4)` (so sibling threads contribute when
/// multi-threaded). Unavailable counters return `Option.None`, never `0`.
#[derive(Debug)]
pub struct HwCounters {
    pub fd_inst: i32,
    pub fd_cycles: i32,
    pub fd_branch_misses: i32,
    pub fd_cache_misses: i32,
    pub slot_cycles: u8,
    pub slot_branch_misses: u8,
    pub slot_cache_misses: u8,
    pub group_count: u8,
    pub darwin_fp: u64,
    pub fd_stlf: i32,
    pub fd_l1d_misses: i32,
    pub fd_dtlb_misses: i32,
    pub fd_llc_misses: i32,
    pub fd_fe_stalls: i32,
    pub fd_be_stalls: i32,
    pub be_dispatch_width: u8,
    pub self_budget_fds: u8,
}

// std/perf.blood
/// Raw scaled readings captured before/after a child run for `HwExtended.diff`.
#[derive(Clone, Copy, Debug)]
pub struct HwExtSnap {
    pub instructions: Option<PerfScaledCount>,
    pub cycles: Option<PerfScaledCount>,
    pub branch_misses: Option<PerfScaledCount>,
    pub cache_misses: Option<PerfScaledCount>,
    pub l1d_misses: Option<PerfScaledCount>,
    pub dtlb_misses: Option<PerfScaledCount>,
    pub llc_misses: Option<PerfScaledCount>,
    pub fe_stalls: Option<PerfScaledCount>,
    pub be_stall_slots: Option<PerfScaledCount>,
    pub stlf_stalls: Option<PerfScaledCount>,
    pub be_dispatch_width: u8,
}

// std/perf.blood
/// Extended snapshot or scaled delta of inherited child PMU counters for `blood profile`.
/// Unavailable counters (e.g. `LLC` `ENOENT` on KVM, non-AMD `be_stall_slots`) stay `Option.None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HwExtended {
    pub instructions: Option<u64>,
    pub cycles: Option<u64>,
    pub branch_misses: Option<u64>,
    pub cache_misses: Option<u64>,
    pub l1d_misses: Option<u64>,
    pub dtlb_misses: Option<u64>,
    pub llc_misses: Option<u64>,
    pub fe_stalls: Option<u64>,
    pub be_stall_slots: Option<u64>,
    pub stlf_stalls: Option<u64>,
    pub be_dispatch_width: u8,
    pub time_enabled: Option<u64>,
    pub time_running: Option<u64>,
}
rt::shown_piece!(HwExtended);
impl std::fmt::Display for HwExtended {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "HwExtended {{ instructions: {}, cycles: {}, branch_misses: {}, cache_misses: {}, l1d_misses: {}, dtlb_misses: {}, llc_misses: {}, fe_stalls: {}, be_stall_slots: {}, stlf_stalls: {}, be_dispatch_width: {}, time_enabled: {}, time_running: {} }}",
            rt::Shown(&self.instructions),
            rt::Shown(&self.cycles),
            rt::Shown(&self.branch_misses),
            rt::Shown(&self.cache_misses),
            rt::Shown(&self.l1d_misses),
            rt::Shown(&self.dtlb_misses),
            rt::Shown(&self.llc_misses),
            rt::Shown(&self.fe_stalls),
            rt::Shown(&self.be_stall_slots),
            rt::Shown(&self.stlf_stalls),
            self.be_dispatch_width,
            rt::Shown(&self.time_enabled),
            rt::Shown(&self.time_running)
        )
    }
}

// std/perf.blood
/// Snapshot or delta of user-space hardware performance counters.
/// Every unavailable counter is `Option.None` — never a fake `0`.
/// `HwCounters.read` (including `Span.end_with` and `Bencher.step_hw`) intentionally leaves
/// `time_enabled` and `time_running` as `Option.None` on all platforms; only
/// `open_profile_{core,mem,aux}` + `snap_extended` + `HwExtended.diff` populate them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HwSample {
    pub instructions: Option<u64>,
    pub cycles: Option<u64>,
    pub branch_misses: Option<u64>,
    pub cache_misses: Option<u64>,
    pub time_enabled: Option<u64>,
    pub time_running: Option<u64>,
}
rt::shown_piece!(HwSample);
impl std::fmt::Display for HwSample {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "HwSample {{ instructions: {}, cycles: {}, branch_misses: {}, cache_misses: {}, time_enabled: {}, time_running: {} }}",
            rt::Shown(&self.instructions),
            rt::Shown(&self.cycles),
            rt::Shown(&self.branch_misses),
            rt::Shown(&self.cache_misses),
            rt::Shown(&self.time_enabled),
            rt::Shown(&self.time_running)
        )
    }
}

// std/perf/stats.blood
/// Why a measurement earned no crown. Each reason names the next action: collect more pairs,
/// quiet the host, split the two populations, or accept that the effect is too small to matter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InconclusiveReason {
    /// Fewer usable pairs than `VerdictConfig.min_samples`.
    InsufficientSamples,
    /// A pair had a zero duration, so no honest ratio exists.
    InvalidSamples,
    /// The confidence interval contains `1.0`: the two sides are indistinguishable.
    OverlappingCi,
    /// The interval is one-sided but inside the `min_effect_permille` indifference band.
    BelowThreshold,
    /// Paired ratios are too dispersed for a quiet-host verdict (MAD/IQR gate) and their
    /// confidence interval does not decisively clear `1.0`.
    Noisy,
    /// Sorted ratios split into two separated clusters, not one population, and their confidence
    /// interval does not decisively clear `1.0`.
    Bimodal,
}
rt::shown_piece!(InconclusiveReason);
impl std::fmt::Display for InconclusiveReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InconclusiveReason::InsufficientSamples => {
                f.write_str("InconclusiveReason.InsufficientSamples")
            }
            InconclusiveReason::InvalidSamples => f.write_str("InconclusiveReason.InvalidSamples"),
            InconclusiveReason::OverlappingCi => f.write_str("InconclusiveReason.OverlappingCi"),
            InconclusiveReason::BelowThreshold => f.write_str("InconclusiveReason.BelowThreshold"),
            InconclusiveReason::Noisy => f.write_str("InconclusiveReason.Noisy"),
            InconclusiveReason::Bimodal => f.write_str("InconclusiveReason.Bimodal"),
        }
    }
}

// std/sys.blood
/// A failed file, process or network operation: why it failed, and the path, program or address
/// it named.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IoError {
    pub kind: IoKind,
    pub path: Str,
}

rt::shown_piece!(IoError);
impl std::fmt::Display for IoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        if !self.path.is_empty() {
            s.push_str(&self.path);
            s.push_str(": ");
        }
        rt::Piece::put(&self.kind, &mut s);
        f.write_str(&s)
    }
}

// std/sys.blood
/// Why a file, pipe, socket, or process operation failed. Removing a directory with children
/// reports `NotEmpty`; a child that outlived its run budget reports `TimedOut`; writing to a
/// closed pipe or socket (`EPIPE`) reports `BrokenPipe`; a non-blocking descriptor with nothing
/// ready, or a non-blocking lock another holder has (`EAGAIN`/`EWOULDBLOCK`, Winsock
/// `WSAEWOULDBLOCK`), reports `WouldBlock`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoKind {
    NotFound,
    /// Permission denied (`EACCES`).
    Denied,
    Exists,
    NotDir,
    IsDir,
    Invalid,
    Other(i32),
    NotEmpty,
    TimedOut,
    BrokenPipe,
    /// A positional read asked for more bytes than the file still holds.
    UnexpectedEof,
    /// Nothing was ready and the descriptor or lock asked not to wait; retry once it is.
    WouldBlock,
    /// Operation not permitted (`EPERM`), distinct from `Denied` (`EACCES`).
    NotPermitted,
}

rt::shown_piece!(IoKind);
impl std::fmt::Display for IoKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        s.push_str(&self.message());
        f.write_str(&s)
    }
}

// std/sys/fs/lock.blood
/// Sharing mode for [[std.sys.Fs.lock_path]], [[std.sys.Fs.try_lock_path]], and
/// [[std.sys.Fs.lock_path_within]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Multiple shared holders may coexist; excludes exclusive holders.
    Shared,
    /// Excludes all other shared and exclusive holders.
    Exclusive,
}
rt::shown_piece!(Kind);
impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Kind::Shared => f.write_str("Kind.Shared"),
            Kind::Exclusive => f.write_str("Kind.Exclusive"),
        }
    }
}

// std/os/poll.blood
/// Linux glibc and musl `struct sigaction` (`152` bytes, 8-aligned): `sa_handler` at 0, `sa_mask`
/// (`128` bytes) at 8, `sa_flags` at 136, and `sa_restorer` at 144. Android's Bionic orders the
/// fields differently.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct LinuxSigaction {
    pub handler: u64,
    pub mask: [u64; 16],
    pub flags: i32,
    pub pad: i32,
    pub restorer: u64,
}

// std/perf/epoch_lock.blood
/// `try_acquire` met a live holder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockBusy {
    pub holder: EpochRecord,
}
rt::shown_piece!(LockBusy);
impl std::fmt::Display for LockBusy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LockBusy {{ holder: {} }}", rt::Shown(&self.holder))
    }
}

// std/perf/epoch_lock.blood
/// `renew` or `release` found the epoch is no longer this owner's: another owner reclaimed it
/// after it went stale. `top` is the highest epoch in the directory now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockLost {
    pub epoch: u64,
    pub top: Option<u64>,
}
rt::shown_piece!(LockLost);
impl std::fmt::Display for LockLost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "LockLost {{ epoch: {}, top: {} }}",
            self.epoch,
            rt::Shown(&self.top)
        )
    }
}

// std/num.blood
/// The error a parser or decoder fails with: `at` is the byte offset of the first input that
/// doesn't fit (the input's length when it ends too soon).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed {
    pub at: u64,
}
rt::shown_piece!(Malformed);
impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Malformed {{ at: {} }}", self.at)
    }
}

// std/cli/spec.blood
/// What `matches` found: every occurrence given, the commands entered (the root first), the
/// per-argument hit index, and the environment fallbacks the entry point sampled. Matching
/// transfers the spec here; pass `spec.clone()` to reuse it or to match against a `const`.
#[derive(Clone, Debug)]
pub struct Matches {
    pub spec: Spec,
    pub hits: Vec<Hit>,
    pub path: Vec<u64>,
    pub index: HitIndex,
    pub env_vals: Vec<EnvVal>,
}

// std/test/memfs.blood
/// In-memory file system for deterministic tests: files, directories (`/` and `.` exist
/// initially) and symlinks. A test owns its `MemFs` and mutates it through the `MemFs` methods'
/// `mut fs` argument; no layer holds it.
#[derive(Clone, Debug)]
pub struct MemFs {
    pub tree: MemTree,
}

// std/mem/mmap_table.blood
/// Linear zero-copy reader over an immutable sorted binary table.
/// Uniquely owns its `std.ReadMap` (or `Bytes`) until `close(move v)` so zero-copy slice borrows
/// never outlive `munmap`; flat fields borrow in place without consuming `v`.
#[derive(Debug)]
pub struct MmapTable {
    pub is_mapped: bool,
    pub map: ReadMap,
    pub mem: Bytes,
    pub header: MmapTableHeader,
}

// std/mem/mmap_table.blood
/// Builder that sorts 32-byte keys and encodes a canonical immutable `MmapTable` image.
#[derive(Clone, Debug)]
pub struct MmapTableBuilder {
    pub keys: Vec<[u8; 32]>,
    pub val_offs: Vec<u64>,
    pub val_lens: Vec<u64>,
    pub val_data: Bytes,
}

// std/sys/fs.blood
/// Opaque witness that an open file is a real host descriptor handled by [[std.sys.SystemFs]].
/// Its `priv` field stays sealed to `std.sys`, so callers outside cannot forge a witness for a
/// virtual [[std.sys.MemFs]] or [[std.sys.SimFs]] descriptor and bypass [[std.sys.Fs.native_fd]];
/// the witness keeps the same borrow lifetime as the open `Fd` it was issued from.
#[derive(Clone, Copy, Debug)]
pub struct NativeFileFd {
    pub inner: BorrowedFd,
}

// std/sys/fs.blood
/// Sealed, non-copyable token minted by [[std.sys.SystemFs]] to authorize the native file watcher.
#[derive(Debug)]
pub struct NativeWatchToken {
    pub _sealed: u8,
    pub _pin: Pinned,
}

// std/sys.blood
/// A child that ran and did not exit zero (`std.sys.Process.run`): how it ended and everything
/// it said, so the failure keeps the child's whole answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nonzero {
    pub output: Output,
}

// std/num.blood
/// The error a lookup fails with when there is nothing to find (`std.text.find`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotFound {}
rt::shown_piece!(NotFound);
impl std::fmt::Display for NotFound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NotFound {}")
    }
}

// std/json/dom.blood
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Number {
    pub text: Str,
}
rt::shown_piece!(Number);
impl std::fmt::Display for Number {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Number {{ text: {} }}", self.text)
    }
}

// std/sys/fs.blood
/// How `std.sys.Fs.open` opens a file: to read it, to read it non-blocking so opening a writerless
/// FIFO never hangs before `Fs.stat_fd` (`ReadNonBlock`), to read and write it in place, to read
/// and write it making it empty when missing without truncating an existing file
/// (`ReadWriteCreate`, as a lock file with holder metadata is), to read it making it empty when
/// missing (`ReadCreate`), or to write it, creating it when it is missing and then truncating it,
/// appending to it, or refusing one already there (`Exists`).
///
/// `ReadNonBlockNoFollow` is `ReadNonBlock` for a name an attacker may have replaced with a link:
/// the kernel refuses a symlink at the final component (`O_NOFOLLOW`; a reparse point is rejected
/// under `FILE_FLAG_OPEN_REPARSE_POINT` on Windows) instead of following it.
///
/// `ReadWriteCreateNoFollow` is `ReadWriteCreate` for a name an attacker may have replaced with a
/// link: the kernel refuses a symlink at the final component (`O_NOFOLLOW`; a reparse point is
/// opened itself under `FILE_FLAG_OPEN_REPARSE_POINT` on Windows) instead of creating the file the
/// link names. `ReadWriteNoFollow` is the same without `O_CREAT`: a missing path fails
/// `NotFound` instead of creating a new file. `WriteOnlyNoFollow` is `WriteOnly` with
/// `O_NOFOLLOW`: it opens an existing file write-only without creating or truncating it and
/// without following a final-component symlink.
///
/// `ReadWriteCreateNew` creates a new file for reading and writing (`O_RDWR | O_CREAT | O_EXCL`),
/// failing `Exists` when the path already exists (including a dangling symbolic link).
/// `ReadWriteCreateTrunc` opens a file for reading and writing, creating it when missing and
/// truncating an existing file to zero length (`O_RDWR | O_CREAT | O_TRUNC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenHow {
    Read,
    ReadNonBlock,
    ReadNonBlockNoFollow,
    WriteOnly,
    WriteOnlyNoFollow,
    ReadWrite,
    ReadWriteCreate,
    ReadWriteCreateNoFollow,
    ReadCreate,
    Truncate,
    Append,
    CreateNew,
    ReadWriteNoFollow,
    ReadWriteCreateNew,
    ReadWriteCreateTrunc,
}

// std/path/os_path.blood
/// Owned, lossless OS path holding raw bytes without requiring UTF-8.
#[derive(Clone, Debug)]
pub struct OsPath {
    pub raw: Bytes,
}

impl Default for OsPath {
    fn default() -> OsPath {
        rt::OsPath::new()
    }
}

impl PartialEq for OsPath {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        rt::bytes::eq(&self.raw, &other.raw)
    }
}
impl Eq for OsPath {}

impl PartialOrd for OsPath {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for OsPath {
    fn cmp(&self, other: &Self) -> Ordering {
        rt::bytes::cmp(&self.raw, &other.raw)
    }
}

impl rt::Hash for OsPath {
    fn hash(&self) -> u64 {
        rt::hash::fnv1a(&self.raw)
    }
}

rt::shown_piece!(OsPath);
impl std::fmt::Display for OsPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        s.push_str(&self.to_str_lossy());
        f.write_str(&s)
    }
}

// std/sys.blood
/// What a finished child process produced (`std.sys.Process.run`); a stream not sent to
/// `Stream.Capture` reads `""`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub status: Exit,
    pub stdout: Str,
    pub stderr: Str,
    /// The child outlived its `RunBudget`, so this run sent it `SIGKILL`: `status` is that
    /// signal, not the program's own exit, and a caller that reports timeouts reads this instead
    /// of guessing from the signal.
    pub timed_out: bool,
    /// The wall milliseconds the child ran, from spawn to reap (`0` for an answer that is no run:
    /// a blank or unstarted slot).
    pub elapsed_ms: u64,
}
rt::shown_piece!(Output);
impl std::fmt::Display for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Output {{ status: {}, stdout: {}, stderr: {}, timed_out: {}, elapsed_ms: {} }}",
            rt::Shown(&self.status),
            self.stdout,
            self.stderr,
            self.timed_out,
            self.elapsed_ms
        )
    }
}

// std/num.blood
/// The error a `checked_*` operation fails with when the exact result doesn't fit its type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overflow {}
rt::shown_piece!(Overflow);
impl std::fmt::Display for Overflow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Overflow {}")
    }
}

// std/text/split.blood
#[derive(Clone, Debug)]
pub struct Pair {
    pub before: Str,
    pub after: Str,
}

// std/cli/error.blood
/// Why a command line was refused, as data.
///
/// Every variant names the command it happened in ([[cli.CmdId]]) and keeps `flag` as the user
/// spelled it, so `-d` and `--depth` stay apart and a renderer needs no argv. `arg` is the
/// field the error is about when there is one ([[cli.ArgId]]); `.None` covers `--help=true`
/// and `--version=false`, which name no field. `suggestion` is the closest option or
/// subcommand name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// A token that starts with `-` and names no option of the command.
    UnknownFlag {
        cmd: CmdId,
        flag: Str,
        suggestion: Option<Str>,
        pass_through_tip: bool,
    },
    /// A word in a subcommand's place that names no subcommand.
    UnknownSubcommand {
        cmd: CmdId,
        name: Str,
        suggestion: Option<Str>,
    },
    /// A positional operand the command has no room for.
    UnexpectedArgument { cmd: CmdId, token: Str },
    /// `--flag=value` on a flag that takes no value.
    UnexpectedValue {
        cmd: CmdId,
        arg: Option<ArgId>,
        flag: Str,
        value: Str,
    },
    /// An option left at the end of the line with too few values. `arg` is `.None` for a
    /// built-in spelling the arena does not declare (`--completions`), where `flag` is the name.
    MissingValue {
        cmd: CmdId,
        arg: Option<ArgId>,
        flag: Str,
        need: u8,
        got: u8,
    },
    /// A value the argument's type refused; `detail` is the domain diagnostic when it has one
    /// (`"unknown encoding 'x'"`), and `expected` is what the type wanted otherwise.
    InvalidValue {
        cmd: CmdId,
        arg: ArgId,
        flag: Str,
        raw: Str,
        expected: Str,
        detail: Str,
    },
    /// A single-value option given twice without `last_wins`.
    Duplicate { cmd: CmdId, arg: ArgId, flag: Str },
    /// Required arguments that were never given.
    MissingRequired { cmd: CmdId, args: Vec<ArgId> },
    /// A command with subcommands that was given none.
    MissingSubcommand(CmdId),
    /// Two arguments a `conflicts:` relation keeps apart, both as the user spelled them.
    Conflict {
        cmd: CmdId,
        first: ArgId,
        first_flag: Str,
        second: ArgId,
        second_flag: Str,
    },
    /// An argument hit without a sibling its `require:` relation demands.
    MissingDependency {
        cmd: CmdId,
        arg: ArgId,
        flag: Str,
        required: ArgId,
    },
    /// A refusal a `decode` (or the program) worded itself.
    Custom { cmd: CmdId, message: Str },
}
rt::shown_piece!(ParseError);
impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::UnknownFlag {
                cmd: v0,
                flag: v1,
                suggestion: v2,
                pass_through_tip: v3,
            } => write!(
                f,
                "ParseError.UnknownFlag {{ cmd: {}, flag: {}, suggestion: {}, pass_through_tip: {} }}",
                rt::Shown(v0),
                v1,
                rt::Shown(v2),
                v3
            ),
            ParseError::UnknownSubcommand {
                cmd: v0,
                name: v1,
                suggestion: v2,
            } => write!(
                f,
                "ParseError.UnknownSubcommand {{ cmd: {}, name: {}, suggestion: {} }}",
                rt::Shown(v0),
                v1,
                rt::Shown(v2)
            ),
            ParseError::UnexpectedArgument { cmd: v0, token: v1 } => write!(
                f,
                "ParseError.UnexpectedArgument {{ cmd: {}, token: {} }}",
                rt::Shown(v0),
                v1
            ),
            ParseError::UnexpectedValue {
                cmd: v0,
                arg: v1,
                flag: v2,
                value: v3,
            } => write!(
                f,
                "ParseError.UnexpectedValue {{ cmd: {}, arg: {}, flag: {}, value: {} }}",
                rt::Shown(v0),
                rt::Shown(v1),
                v2,
                v3
            ),
            ParseError::MissingValue {
                cmd: v0,
                arg: v1,
                flag: v2,
                need: v3,
                got: v4,
            } => write!(
                f,
                "ParseError.MissingValue {{ cmd: {}, arg: {}, flag: {}, need: {}, got: {} }}",
                rt::Shown(v0),
                rt::Shown(v1),
                v2,
                v3,
                v4
            ),
            ParseError::InvalidValue {
                cmd: v0,
                arg: v1,
                flag: v2,
                raw: v3,
                expected: v4,
                detail: v5,
            } => write!(
                f,
                "ParseError.InvalidValue {{ cmd: {}, arg: {}, flag: {}, raw: {}, expected: {}, detail: {} }}",
                rt::Shown(v0),
                rt::Shown(v1),
                v2,
                v3,
                v4,
                v5
            ),
            ParseError::Duplicate {
                cmd: v0,
                arg: v1,
                flag: v2,
            } => write!(
                f,
                "ParseError.Duplicate {{ cmd: {}, arg: {}, flag: {} }}",
                rt::Shown(v0),
                rt::Shown(v1),
                v2
            ),
            ParseError::MissingRequired { cmd: v0, args: v1 } => write!(
                f,
                "ParseError.MissingRequired {{ cmd: {}, args: {} }}",
                rt::Shown(v0),
                rt::Shown(v1)
            ),
            ParseError::MissingSubcommand(v0) => write!(
                f,
                "ParseError.MissingSubcommand {{ cmd: {} }}",
                rt::Shown(v0)
            ),
            ParseError::Conflict {
                cmd: v0,
                first: v1,
                first_flag: v2,
                second: v3,
                second_flag: v4,
            } => write!(
                f,
                "ParseError.Conflict {{ cmd: {}, first: {}, first_flag: {}, second: {}, second_flag: {} }}",
                rt::Shown(v0),
                rt::Shown(v1),
                v2,
                rt::Shown(v3),
                v4
            ),
            ParseError::MissingDependency {
                cmd: v0,
                arg: v1,
                flag: v2,
                required: v3,
            } => write!(
                f,
                "ParseError.MissingDependency {{ cmd: {}, arg: {}, flag: {}, required: {} }}",
                rt::Shown(v0),
                rt::Shown(v1),
                v2,
                rt::Shown(v3)
            ),
            ParseError::Custom {
                cmd: v0,
                message: v1,
            } => write!(
                f,
                "ParseError.Custom {{ cmd: {}, message: {} }}",
                rt::Shown(v0),
                v1
            ),
        }
    }
}

// std/path.blood
/// Path syntax rules: POSIX (`'/'` only, no volume prefixes) or Windows (`'/'` and `'\\'`,
/// drive letters, UNC shares, `\\?\` verbatim, and `\\.\` device prefixes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathFlavor {
    Posix,
    Windows,
}

// std/enc.blood
/// Which bytes `push_percent` leaves alone. Letters, digits and `-` `.` `_` are always kept.
/// `Component` also keeps `~` (RFC 3986 unreserved, like JavaScript's `encodeURIComponent`);
/// `Path` also keeps `~` `/` `:` `@` `!` `$` `&` `'` `(` `)` `*` `+` `,` `;` `=`; `Query` (a key or
/// value inside a query) keeps `~` `/` `?` `:` `@` `!` `$` `'` `(` `)` `*` `,` `;`; `Form`
/// (`application/x-www-form-urlencoded`) keeps `*` and writes a space as `+`.
#[derive(Clone, Copy, Debug)]
pub enum PercentSet {
    Component,
    Path,
    Query,
    Form,
}

// std/perf.blood
/// 64-byte `struct perf_event_attr` (`PERF_ATTR_SIZE_VER0`), little-endian layout shared by
/// Linux x86_64 and aarch64.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct PerfEventAttr {
    pub kind: u32,
    pub size: u32,
    pub config: u64,
    pub sample_period: u64,
    pub sample_type: u64,
    pub read_format: u64,
    pub flags: u64,
    pub wakeup_events: u32,
    pub bp_type: u32,
    pub config1: u64,
}
const _: () = assert!(
    size_of::<PerfEventAttr>()
        == size_of::<u32>()
            + size_of::<u32>()
            + size_of::<u64>()
            + size_of::<u64>()
            + size_of::<u64>()
            + size_of::<u64>()
            + size_of::<u64>()
            + size_of::<u32>()
            + size_of::<u32>()
            + size_of::<u64>(),
    "no padding"
);

// std/perf.blood
/// 24-byte reading when `read_format = PERF_FORMAT_TOTAL_TIME_ENABLED | TOTAL_TIME_RUNNING`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct PerfScaledCount {
    pub value: u64,
    pub time_enabled: u64,
    pub time_running: u64,
}
const _: () = assert!(
    size_of::<PerfScaledCount>() == size_of::<u64>() + size_of::<u64>() + size_of::<u64>(),
    "no padding"
);

// std/perf/stats.blood
/// The verdict `blood` may print: `Faster`/`Slower` only when the whole confidence interval clears
/// the practical-effect band, otherwise `Inconclusive` carrying the exact reason.
/// `ratio` is `median(baseline / candidate)`, so `1.10` means the candidate is 10% faster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PerfVerdict {
    Faster {
        ratio: f64,
        ci_lo: f64,
        ci_hi: f64,
    },
    Slower {
        ratio: f64,
        ci_lo: f64,
        ci_hi: f64,
    },
    Inconclusive {
        ratio: f64,
        ci_lo: f64,
        ci_hi: f64,
        reason: InconclusiveReason,
    },
}
rt::shown_piece!(PerfVerdict);
impl std::fmt::Display for PerfVerdict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PerfVerdict::Faster {
                ratio: v0,
                ci_lo: v1,
                ci_hi: v2,
            } => write!(
                f,
                "PerfVerdict.Faster {{ ratio: {}, ci_lo: {}, ci_hi: {} }}",
                rt::Shown(v0),
                rt::Shown(v1),
                rt::Shown(v2)
            ),
            PerfVerdict::Slower {
                ratio: v0,
                ci_lo: v1,
                ci_hi: v2,
            } => write!(
                f,
                "PerfVerdict.Slower {{ ratio: {}, ci_lo: {}, ci_hi: {} }}",
                rt::Shown(v0),
                rt::Shown(v1),
                rt::Shown(v2)
            ),
            PerfVerdict::Inconclusive {
                ratio: v0,
                ci_lo: v1,
                ci_hi: v2,
                reason: v3,
            } => write!(
                f,
                "PerfVerdict.Inconclusive {{ ratio: {}, ci_lo: {}, ci_hi: {}, reason: {} }}",
                rt::Shown(v0),
                rt::Shown(v1),
                rt::Shown(v2),
                rt::Shown(v3)
            ),
        }
    }
}

// std/sys/process/capture.blood
/// A running child process with a writable `stdin` pipe (`std.sys.spawn_stdin`).
/// Structurally linear via `guard` and `sigpipe` (which holds a scoped, reference-counted
/// `SIG_IGN` while a POSIX `stdin` pipe is open): every handle must be consumed by
/// `PipeChild.close(move c)`, `PipeChild.close_exit(move c)`, or `PipeChild.abort(move c)`,
/// leaving zero leaked descriptors, lingering `SIGPIPE` overrides, or zombie processes.
#[derive(Debug)]
pub struct PipeChild {
    pub guard: PipeChildGuard,
    pub child: Child,
    pub stdin: PipeEnds,
    pub nonblock_in: bool,
    pub poller: Vec<Poller>,
    pub events: Vec<PollEvent>,
    pub scratch: Vec<u8>,
    pub program: Str,
    pub out_bytes: Vec<u8>,
    pub err_bytes: Vec<u8>,
    pub win: WinPipeChild,
    pub sigpipe: Option<SigpipeGuard>,
}

// std/sys/process.blood
/// Both ends of one pipe as `pipe` writes them.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct PipePair {
    pub read: i32,
    pub write: i32,
}

// std/os.blood
/// The descriptors one `poll` waits on at once: sixteen `struct pollfd` in a row (128 bytes),
/// `nfds` counting the filled ones at the front. A wait on more goes in rounds, or through
/// `std.os.Poll`, the kernel's own readiness queue. `Libc.poll` takes one of these by pointer.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct PollBatch {
    pub items: [PollFd; 16],
}

// std/perf.blood
/// Stack chunk buffer for `/proc/self/status` so `peak_rss_bytes` allocates zero heap memory.
#[derive(Clone, Debug)]
#[repr(C)]
pub struct ProcStatusBuf {
    pub bytes: [u8; 1024],
}

// std/json/emit.blood
/// Options controlling optional JSON string escapes beyond RFC 8259's mandatory set
/// (`0x00..=0x1f`, `"`, and `\`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PutStrOptions {
    /// Escape ASCII DEL (`0x7f`) as `\u007f` (matches `jq`).
    pub escape_del: bool,
    /// Escape non-ASCII Unicode scalars (`>= U+0080`) as lowercase `\uXXXX` or UTF-16 surrogate pairs.
    pub escape_non_ascii: bool,
}
rt::shown_piece!(PutStrOptions);
impl std::fmt::Display for PutStrOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "PutStrOptions {{ escape_del: {}, escape_non_ascii: {} }}",
            self.escape_del, self.escape_non_ascii
        )
    }
}

// std/sys.blood
/// A command whose words are the OS bytes they are: `argv[0]` names the program, the rest are its
/// arguments, and `cwd` is the directory it runs in (empty keeps the caller's own). A path the OS
/// stores as bytes that are not UTF-8 reaches a child through this shape, so no caller has to make
/// a `str` hold a name a decoder cannot carry. Runs via [[std.sys.run_bytes_batch]], [[std.sys.run_raw_inherit]], [[std.sys.spawn_stdin_raw]], and [[std.sys.spawn_stdout_raw]].
#[derive(Clone, Debug)]
pub struct RawCommand {
    pub argv: Vec<Bytes>,
    pub cwd: Str,
    /// Optional explicit child environment (`None` inherits the host environment; `Some(env)`
    /// replaces it without mutating the parent process, preserving raw bytes and duplicate order
    /// on POSIX, and requiring valid WTF-8 with first-wins ASCII case-insensitive deduplication
    /// on Windows).
    pub env: Option<EnvMap>,
    /// Optional raw Windows `CreateProcessW` argument tail appended verbatim after the quoted
    /// `program` name without MSVCRT `\\"` escaping (matching `std.sys.Command.raw_win_args`).
    pub raw_win_args: Option<Str>,
}

// std/os/fd/dirent.blood
// ============================================================================
// Streaming raw directory cursor (`RawDirent` + `DirCursor`) & `remove_tree_at_bytes`
// ============================================================================
/// Zero-copy coordinates of one non-dot entry inside a `DirCursor` buffer (`buf[name_off..name_off + name_len]`,
/// guaranteed NUL-terminated at `buf[name_off + name_len] == 0`). `dtype` is the kernel `DT_*` byte
/// (`0` = `DT_UNKNOWN`, `4` = `DT_DIR`, `8` = `DT_REG`, `10` = `DT_LNK`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawDirent {
    pub name_off: u64,
    pub name_len: u64,
    pub dtype: u8,
    pub hidden: bool,
    pub ino: u64,
}
rt::shown_piece!(RawDirent);
impl std::fmt::Display for RawDirent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RawDirent {{ name_off: {}, name_len: {}, dtype: {}, hidden: {}, ino: {} }}",
            self.name_off, self.name_len, self.dtype, self.hidden, self.ino
        )
    }
}

// std/cli/lib.blood
/// One positional argument carrying lossless OS bytes ([[std.path.OsPath]]) and whether it
/// appeared after a literal `--`, so a file tool keeps non-UTF-8 paths and tells `-` (stdin)
/// from `-- -` (a literal file named `-`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawOperand {
    /// The operand's raw bytes.
    pub path: OsPath,
    /// Whether the operand appeared after a literal `--` (not merely after `trailing_var_arg`
    /// stopped option scanning).
    pub after_double_dash: bool,
}
rt::shown_piece!(RawOperand);
impl std::fmt::Display for RawOperand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RawOperand {{ path: {}, after_double_dash: {} }}",
            rt::Shown(&self.path),
            self.after_double_dash
        )
    }
}

// std/sys/process/capture/read_pipe.blood
/// A running child process with an owned readable `stdout` byte pipe ([[std.sys.spawn_stdout_raw]]).
/// Linear: consume every handle with [[std.sys.ReadPipeChild.close]] or
/// [[std.sys.ReadPipeChild.abort]].
#[derive(Debug)]
pub struct ReadPipeChild {
    pub child: Child,
    pub stdout: PipeEnd,
    pub program: Str,
    pub eof: bool,
    pub win: WinReadPipeChild,
}

// std/bytes/cursor.blood
/// A zero-allocation, `Copy` read cursor over a borrowed `[u8]` slice.
///
/// Invariant: `0 <= pos <= bytes.len()`. Fields are private so callers cannot advance past the
/// end; copy a `Reader` value directly to bookmark and rewind a position.
#[derive(Clone, Copy, Debug)]
pub struct Reader<'a> {
    pub bytes: &'a [u8],
    pub pos: u64,
}

// std/heap/binary_heap.blood
/// Wrapper that reverses the [[std.Ord]] order of `T`. Store `std.Reverse<T>` in a
/// [[std.BinaryHeap]] to get a min-heap (or pass it to a sort) with zero code duplication and
/// no runtime branch in sifting. Unordered values such as floating-point `NaN` stay unordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct Reverse<T> {
    /// The wrapped value.
    pub value: T,
}
impl<T: rt::Hash> rt::Hash for Reverse<T> {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.value)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

impl<T: Ord> PartialOrd for Reverse<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<T: Ord> Ord for Reverse<T> {
    #[inline(always)]
    fn cmp(&self, other: &Self) -> Ordering {
        other.value.cmp(&self.value)
    }
}

// std/rand.blood
/// A random stream's state; every draw takes it `mut` and moves it on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    pub state: u64,
}
rt::shown_piece!(Rng);
impl std::fmt::Display for Rng {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Rng {{ state: {} }}", self.state)
    }
}

// std/perf.blood
/// Child `rusage` counters collected from `wait4(2)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RusageDelta {
    pub peak_rss_bytes: Option<u64>,
    pub minor_faults: u64,
    pub major_faults: u64,
    pub voluntary_csw: u64,
    pub involuntary_csw: u64,
    pub user_ns: u64,
    pub sys_ns: u64,
}
rt::shown_piece!(RusageDelta);
impl std::fmt::Display for RusageDelta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "RusageDelta {{ peak_rss_bytes: {}, minor_faults: {}, major_faults: {}, voluntary_csw: {}, involuntary_csw: {}, user_ns: {}, sys_ns: {} }}",
            rt::Shown(&self.peak_rss_bytes),
            self.minor_faults,
            self.major_faults,
            self.voluntary_csw,
            self.involuntary_csw,
            self.user_ns,
            self.sys_ns
        )
    }
}

// std/tasks.blood
#[derive(Debug)]
pub struct ScopeFrame {
    pub on_exit: ScopeExit,
    /// The mask word it was opened under in a native `defer`, else `0`. The shield begins once `hub` is
    /// on the unwind list and ends before `hub` leaves it, so a trap that skips the exit still ends it.
    pub outer_mask: u64,
    pub parent_cancel_addr: u64,
    pub max_concurrency: Option<u64>,
    /// `live` counts every child not yet reaped: at most max_concurrency of the owner's forks run at
    /// once, an owner fork past it parks until one ends, and a scope's exit waits for them all
    /// ([[det_scope_exit]]), so no child or reaper outlives the frame whose cells it writes.
    pub cancel_cell: ScopeCell,
    pub task_seq: ScopeCell,
    pub rng_cell: ScopeCell,
    pub live: ScopeCell,
    /// The fiber (thread natively) that entered the scope: the one fiber that may wait for a slot
    /// ([[det_take_slot]]) and the one that exits it, so no fork is ever waiting while the scope exits.
    pub owner: u64,
    /// The scope's node on its thread's open-scope list ([[std.rt.pool_scope_link]]), linked at its
    /// first tracked (`TLS_EXPORT_DEPTH != 0`) pool fork: `SCOPE_UNLINKED` until then.
    pub node: ScopeNode,
    /// Stack-inline waker hub and thread-pinning marker (`!Portable && !Shareable`, `0 B` heap).
    pub hub: CancelHubSlot,
    pub _pin: Pinned,
}

// std/crypto/sha1.blood
/// A running FIPS 180-4 SHA-1 digest keeping native 32-bit chaining words and a 64-byte partial
/// block. Legacy formats only: SHA-1 is broken for collision resistance; use [[Sha256]] for
/// authentication or integrity against an attacker.
#[derive(Clone, Copy, Debug)]
pub struct Sha1 {
    pub state: [u32; 5],
    pub block: [u8; 64],
    pub fill: u64,
    pub total: u64,
    pub wiped: bool,
}

// std/crypto/sha256.blood
/// A running FIPS 180-4 SHA-256 digest keeping native 32-bit chaining words so
/// `sha256_blocks` compresses directly in place.
#[derive(Clone, Copy, Debug)]
pub struct Sha256 {
    pub state: [u32; 8],
    pub block: [u8; 64],
    pub fill: u64,
    pub total: u64,
    pub wiped: bool,
}

// std/cli/complete.blood
/// A shell whose completion script [[cli.complete]] can emit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    /// A bash function registered with `complete -F`.
    Bash,
    /// A zsh `_arguments` file with `#compdef`.
    Zsh,
    /// A fish list of `complete` entries.
    Fish,
}
rt::shown_piece!(Shell);
impl std::fmt::Display for Shell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Shell::Bash => f.write_str("Shell.Bash"),
            Shell::Zsh => f.write_str("Shell.Zsh"),
            Shell::Fish => f.write_str("Shell.Fish"),
        }
    }
}

// std/sys/process.blood
/// A `sigset_t`: 4 bytes on Darwin and 128 on glibc Linux. Signal `n` is bit `n - 1` of the
/// first word on both, so a set of the low signals is that one word.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SigSet {
    pub words: [u64; 16],
}

// std/sys/signals.blood
/// A process signal a program may watch: the interactive three (`SIGINT`, `SIGTERM`,
/// `SIGHUP`), the quit key a shell keeps for a core dump (`SIGQUIT`), and the two application
/// signals (`SIGUSR1`, `SIGUSR2`). `SIGKILL` and `SIGSTOP` can be neither caught nor
/// ignored, so no watcher names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Int,
    Term,
    Hup,
    Quit,
    Usr1,
    Usr2,
}
rt::shown_piece!(Signal);
impl std::fmt::Display for Signal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Signal::Int => f.write_str("Signal.Int"),
            Signal::Term => f.write_str("Signal.Term"),
            Signal::Hup => f.write_str("Signal.Hup"),
            Signal::Quit => f.write_str("Signal.Quit"),
            Signal::Usr1 => f.write_str("Signal.Usr1"),
            Signal::Usr2 => f.write_str("Signal.Usr2"),
        }
    }
}

// std/sys/signals.blood
/// One owned signal watcher. `fd` owns the kernel descriptor (`Some(Fd)` for a Darwin `kqueue`
/// or Linux `signalfd`, `None` for a tape watcher), `mask` holds the watched signals as
/// [[std.sys.Signal.mask_bit]] bits, `mock_id` is `0` for an OS watcher and `1` or more for
/// one [[std.sys.Signals.Test]] made, and `owner_tid` is the Linux thread that opened it, the
/// only thread whose `sigprocmask` state its close may put back. Every op borrows it and `close`
/// spends it, so one watcher has one owner and a handle used after its close is refused by the
/// checker.
#[derive(Debug)]
pub struct SignalWatcher {
    pub fd: Option<Fd>,
    pub mask: u8,
    pub mock_id: u64,
    pub owner_tid: u64,
    /// Heap-pinned 48-byte `[u64; 6]` per-signal sequence cursor on Windows (`0` on POSIX/mock).
    pub win_cursor: u64,
}

// std/sys/signals.blood
/// Linear guard that keeps `SIGPIPE` ignored while live, serialized and reference-counted under the
/// process-wide signal table lock (which holds the full platform `sigaction` saved on `0 -> 1`).
/// Only when the `0 -> 1` guard replaced a non-`SIG_IGN` disposition (`owned == true`) does the
/// final `1 -> 0` [[std.sys.SigpipeGuard.restore]] (or [[std.sys.SigpipeGuard.reraise]], which also
/// sends `SIGPIPE` to this process) put the full saved `sigaction` back (preserving an inherited
/// `SIG_IGN` such as `trap '' PIPE`).
#[derive(Debug)]
pub struct SigpipeGuard {
    pub active: bool,
    pub is_owned: bool,
}

// std/sim/fs.blood
/// The two tiers: `live` is what reads see and `disk` what a crash keeps. `ino` and `disk_ino`
/// name the file id each path reaches in each tier; `synced` holds each id's last flushed bytes,
/// so a name that lands later lands with what its file had flushed. Construct with `sim_fs` and
/// mutate through `sim_fs_run`, `sim_fs_crash`, or `sim_fs_crash_from` so `dirty_sync` stays
/// aligned with `files_by_id`, `synced`, and `disk.files`.
#[derive(Clone, Debug)]
pub struct SimFs {
    pub live: MemTree,
    pub disk: MemTree,
    pub ino: Map<Str, u64>,
    pub disk_ino: Map<Str, u64>,
    pub disk_link_ino: Map<Str, u64>,
    pub disk_dir_ino: Map<Str, u64>,
    pub synced: Map<u64, Vec<u8>>,
    pub files_by_id: Map<u64, Vec<u8>>,
    pub mtime_by_id: Map<u64, i64>,
    pub disk_mtime: Map<u64, i64>,
    pub clock_ns: i64,
    pub pending: Vec<SimRename>,
    pub pending_exchanges: Vec<SimExchange>,
    pub same_parent_origins: Vec<SimOrigin>,
    pub next_seq: u64,
    pub fds: Vec<Option<SimFd>>,
    pub free_fds: Vec<u64>,
    pub diverged_inodes: Set<u64>,
    pub dirty_sync: Map<u64, SimSyncDirty>,
    pub has_unlinked_open: bool,
    pub ranges: Vec<SimRangeLock>,
    pub next_id: u64,
    pub ops: u64,
    pub faults: SimFsFaults,
    pub read_ops: u64,
    pub meta_ops: u64,
    pub eintr_ops: u64,
    pub write_ops: u64,
    pub ordered_epoch: u64,
    pub barriers: Vec<SimBarrier>,
    /// Mutating edges seen since [[std.sim.SimOp.Cut]] last reset the count, including failing ops
    /// that already mutated state (short writes and `drop_dirty_on_sync_eio` drops).
    pub edges: u64,
    /// The edge [[std.sim.SimOp.Cut]] stops at (`0`: never).
    pub cut_at: u64,
    pub cut_before: bool,
    /// Whether the armed cut fired (so a sweep can tell it from a real failure).
    pub cut_hit: bool,
}

// std/sim/fs.blood
/// What a `SimDisk` fails on purpose: the `eio_at`th write, sync or truncate fails `EIO` (`0`:
/// never), and one that would grow the files past `space` bytes fails `ENOSPC` (`0`: no cap).
/// Optional fields fault reads, metadata, `EINTR` (bitmask of I/O calls), descriptor short writes
/// (prefix applied then `EIO`), dropping dirty file pages when sync fails `EIO`, volatile global
/// write-order barriers for `SyncMode.Ordered` (`ordered_volatile`), and intra-512 B sector tears
/// (`subsector_tear`). A lock another descriptor holds fails `EAGAIN` with no fault set.
#[derive(Clone, Copy, Debug)]
pub struct SimFsFaults {
    pub eio_at: u64,
    pub space: u64,
    pub eintr_mask: u64,
    pub read_eio_at: u64,
    pub meta_eio_at: u64,
    pub short_write_at: u64,
    pub drop_dirty_on_sync_eio: bool,
    pub ordered_volatile: bool,
    pub subsector_tear: bool,
}

// std/sim/fs.blood
/// One `std.sys.Fs` call as `std.sim.Disk.run` takes it; a descriptor is its raw number.
#[derive(Clone, Debug)]
pub enum SimOp {
    Read(Str),
    /// A whole-file replacement, durable the moment it answers, as `std.sys.Fs.write` is
    /// (`std.os.save_atomic`): it lands the bytes and the name together, so no later `fsync` is owed.
    Write {
        path: Str,
        bytes: Vec<u8>,
    },
    List(Str),
    Stat(Str),
    Remove(Str),
    Rename {
        from: Str,
        to: Str,
    },
    Exchange {
        from: Str,
        to: Str,
    },
    Link {
        from: Str,
        to: Str,
    },
    Symlink {
        target: Str,
        link: Str,
    },
    SetTimes {
        path: Str,
        atime: FileTime,
        mtime: FileTime,
        follow: bool,
    },
    CreateDir(Str),
    ReadLink(Str),
    Resolve(Str),
    Exists(Str),
    MakeDirAll(Str),
    RemoveTree(Str),
    Open {
        path: Str,
        how: OpenHow,
    },
    ReadSome(i32),
    ReadSomeMax {
        fd: i32,
        max_bytes: u64,
    },
    ReadAt {
        fd: i32,
        at: u64,
        len: u64,
    },
    WriteAt {
        fd: i32,
        at: u64,
        bytes: Vec<u8>,
    },
    WriteFd {
        fd: i32,
        bytes: Vec<u8>,
    },
    Sync(i32),
    /// Flush `fd` under `mode`: `Stable` persists like `Sync` (draining prior barriers); `Ordered`
    /// persists like `Sync` unless `ordered_volatile` is set, in which case it records a global
    /// monotonic write-order barrier without updating durable storage.
    SyncAs {
        fd: i32,
        mode: SyncMode,
    },
    /// Whether `ordered_volatile` is enabled (returns `Flag` without advancing counters or edges).
    OrderedVolatile,
    Lock {
        fd: i32,
        how: FlockMode,
    },
    StatFd(i32),
    Truncate {
        fd: i32,
        len: u64,
    },
    SetTimesFd {
        fd: i32,
        atime: FileTime,
        mtime: FileTime,
    },
    Close(i32),
    /// Replace the whole simulated disk with an empty one (counters and faults reset).
    Reset,
    /// Arm a deterministic power-loss cut at mutating edge `at`, or reset the edge count
    /// (`at: 0`) for a baseline pass. `before` cuts just before that edge applies; otherwise
    /// just after it lands in the live tier.
    Cut {
        at: u64,
        before: bool,
    },
    /// How many mutating edges the disk has seen, and whether the armed cut fired.
    CutState,
    /// Replay a power loss from `seed` at the cut: unsynced names land or drop, and dirty
    /// files keep their durable bytes, land whole, or tear at a seed-drawn offset.
    CutCrash(u64),
    /// Snapshot of durable disk files `(path, bytes)`, sorted by path for determinism.
    Dump,
}

// std/sim/fs.blood
/// What a `SimOp` answers.
#[derive(Clone, Debug)]
pub enum SimOut {
    Done,
    Bytes(Vec<u8>),
    Text(Str),
    Entries(Vec<DirEntry>),
    Meta(Stat),
    Flag(bool),
    Fd(i32),
    Cut { edges: u64, hit: bool },
    Files(Vec<(Str, Vec<u8>)>),
}

// std/crypto/siphash.blood
/// A 128-bit secret key for keyed SipHash (`k0` low word, `k1` high word, little-endian).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SipKey {
    pub k0: u64,
    pub k1: u64,
}

// std/os.blood
/// The buffer a kernel call fills through a pointer: 128 zero bytes, enough for `getsockopt`
/// (`TCP_INFO`, 104 or 112 bytes; an integer option takes the first 4, `std.os.get_option`) and
/// `ioctl`'s request-sized argument (a `struct winsize` is 8, a `termios` 72). The caller reads the
/// bytes back in the layout its `level`/`request` defines.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SockValue {
    pub bytes: [u8; 128],
}

// std/bytes.blood
/// A byte range inside a `Bytes`, as offsets rather than a slice. Growing or appending keeps
/// earlier spans valid across reallocation, whereas compacting with `Bytes.consume` drops the
/// prefix and shifts any remaining tail left to offset `0` without adjusting saved `Span` values;
/// subtract `count` from surviving offsets, or discard or re-parse spans afterward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub off: u32,
    pub len: u32,
}
rt::shown_piece!(Span);
impl std::fmt::Display for Span {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Span {{ off: {}, len: {} }}", self.off, self.len)
    }
}

// std/sys/process.blood
/// A `posix_spawn_file_actions_t` as `posix_spawn_file_actions_init` fills it, kept as words
/// because the layout differs by host: one opaque pointer on Darwin, and 80 bytes on glibc
/// Linux — two ints, a heap `__actions` pointer and 64 of pad — so 96 bytes hold every host's
/// object. Zeroed words are a live empty set the host's calls accept, and copies share the
/// words, so the host's heap pointer inside them stays the one set.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SpawnActions {
    pub words: [u64; 12],
}

// std/sys/process.blood
/// A `posix_spawnattr_t` as `posix_spawnattr_init` fills it, kept as words like `SpawnActions`:
/// one opaque pointer on Darwin and 336 bytes on glibc Linux, so 384 bytes hold every host's.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SpawnAttrs {
    pub words: [u64; 48],
}

// std/sys.blood
/// Options for streaming and inherited-stream child launches (`spawn_io`, `spawn_stdin_raw`,
/// `spawn_stdout_raw`, `run_raw_inherit`). `spawn_io` supports `Stream.Capture`,
/// `Stream.MergeStdout`, and `detached`; `Stream.Capture` and `detached` are forbidden on raw
/// launches (failing `IoKind.Invalid`), and `spawn_stdout_raw` requires `stdout` to be
/// `Stream.Inherit` as the placeholder for the owned pipe it creates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnOptions {
    pub stdin: StdinMode,
    pub stdout: Stream,
    pub stderr: Stream,
    pub own_group: bool,
    pub reset_sigpipe: bool,
    /// Starts the child in a new session (`POSIX_SPAWN_SETSID` on POSIX;
    /// `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP` without creating a kill-on-close Job Object
    /// for this handle on Windows) so it has no controlling console and can outlive the caller once
    /// released via [[std.sys.IoChild.detach]]. Implies process-group leadership on POSIX. On
    /// Windows, skipping this handle's own Job Object means `abort()` or timeout terminates only
    /// the direct child process (not grandchildren, unlike POSIX `kill(-pid)`), and the child
    /// still inherits any enclosing Job Object the launcher itself belongs to. Only supported by
    /// [[std.sys.spawn_io]].
    pub detached: bool,
}

// std/sys/process.blood
/// The `pid_t` `posix_spawn` writes its child into.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SpawnPid {
    pub value: i32,
}

// std/sys/process.blood
/// The `int` `waitpid` writes a child's wait status into.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SpawnStatus {
    pub value: i32,
}

// std/cli/spec.blood
/// Every command and argument of a program, the root first. Help, usage, errors and parsing
/// all read this one value.
#[derive(Clone, Debug)]
pub struct Spec {
    pub cmds: Vec<Cmd>,
    pub args: Vec<Arg>,
    pub version: Str,
    pub after_help: Str,
    /// Usage lines printed verbatim under `Usage:`; empty renders the computed line.
    pub usage_lines: Vec<Str>,
    /// The column help wraps at, in terminal cells (`0` leaves every line unwrapped).
    pub wrap: u64,
    /// How [[cli.render_error]] words a refused command line.
    pub error_style: ErrorStyle,
}

// std/sys/fs.blood
/// Metadata for a path or descriptor. Use [[std.sys.Stat.file_id]] to compare files:
/// the low inode word alone can collide, or even be zero, on ReFS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stat {
    pub kind: FileKind,
    pub len: u64,
    pub modified: Timestamp,
    pub inode: u64,
    pub inode_hi: u64,
    /// Raw `st_mode` word on host filesystems (type + permission bits, non-zero for every real
    /// POSIX file); `0` on virtual/in-memory layers that do not track POSIX permission bits.
    pub mode: u16,
    /// Device / volume identifier (`st_dev` on POSIX, `FILE_ID_INFO.VolumeSerialNumber` on Win32); `0` on
    /// single-volume virtual/in-memory layers.
    pub dev: u64,
    /// Status-change timestamp (`ctime`: `st_ctim` on Linux, `st_ctimespec` on Darwin,
    /// `FILE_BASIC_INFO.ChangeTime` on Win32 falling back to `ftCreationTime` when unavailable or
    /// on handle-denied fallbacks), saturated to `i64` nanoseconds like `modified`; Unix epoch
    /// (`ns: 0`) on virtual/in-memory layers and devices without a change timestamp.
    pub changed: Timestamp,
    /// Number of hard links to this inode. `0` means unlinked or unavailable; providers that
    /// cannot determine the count must leave it at `0`, never assume a single link. For
    /// directories the count is filesystem-specific (virtual filesystems count live names).
    pub nlink: u64,
}
rt::shown_piece!(Stat);
impl std::fmt::Display for Stat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Stat {{ kind: {}, len: {}, modified: {}, inode: {}, inode_hi: {}, mode: {}, dev: {}, changed: {}, nlink: {} }}",
            rt::Shown(&self.kind),
            self.len,
            rt::Shown(&self.modified),
            self.inode,
            self.inode_hi,
            self.mode,
            self.dev,
            rt::Shown(&self.changed),
            self.nlink
        )
    }
}

// std/sys/fs/stat.blood
/// The `struct stat` field offsets of the build target's kernel, one place: every reader of
/// a `struct stat` indexes it. `st_dev` starts at byte 0 (`dev_mask` width); `st_rdev` sits at
/// 8-byte-aligned word `rdev_at` (`rdev_mask` width); `st_mode`, `st_nlink` and Darwin `st_flags`
/// use a word and shift; `st_size`, `st_blocks`, `st_ino`, `st_atim`, `st_mtim`, `st_ctim` and
/// Darwin's `st_birthtim` are whole words (nanoseconds in the following word), and `birth_at` is
/// `None` where the kernel states no birth time.
#[derive(Clone, Copy, Debug)]
pub struct StatLayout {
    pub dev_mask: u64,
    pub rdev_at: u64,
    pub rdev_mask: u64,
    pub mode_at: u64,
    pub mode_shift: i64,
    pub nlink_at: u64,
    pub nlink_shift: u64,
    pub nlink_mask: u64,
    pub size_at: u64,
    pub blocks_at: u64,
    pub atime_at: u64,
    pub mtime_at: u64,
    pub ctime_at: u64,
    pub ino_at: u64,
    pub uid_at: u64,
    pub uid_shift: u64,
    pub gid_at: u64,
    pub gid_shift: u64,
    pub flags_at: u64,
    pub flags_shift: u64,
    /// The word index where `st_birthtim` starts, or `None` on a kernel whose `struct stat` states no
    /// birth time (Linux, Windows, WASM), where [[std.sys.stat_birth]] answers `None`.
    pub birth_at: Option<u64>,
}

// std/os/fd/statx.blood
/// Fixed-width 256-byte Linux `struct statx` UAPI buffer (`<linux/stat.h>`). Pure integer fields
/// keep foreign tag validation zero-cost on every `statx(2)` call.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct StatxBuf {
    pub mask: u32,
    pub blksize: u32,
    pub attributes: u64,
    pub nlink: u32,
    pub uid: u32,
    pub gid: u32,
    pub mode: u16,
    pub pad0: u16,
    pub ino: u64,
    pub size: u64,
    pub blocks: u64,
    pub attributes_mask: u64,
    pub atime_sec: i64,
    pub atime_nsec: u32,
    pub atime_pad: i32,
    pub btime_sec: i64,
    pub btime_nsec: u32,
    pub btime_pad: i32,
    pub ctime_sec: i64,
    pub ctime_nsec: u32,
    pub ctime_pad: i32,
    pub mtime_sec: i64,
    pub mtime_nsec: u32,
    pub mtime_pad: i32,
    pub rdev_major: u32,
    pub rdev_minor: u32,
    pub dev_major: u32,
    pub dev_minor: u32,
    pub spare: [u64; 14],
}

// std/sys.blood
/// Where a child's stdin comes from: inherited from the caller (`Inherit`), connected to the
/// host null device (`Null`), or fed through a pipe the caller owns (`Pipe`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StdinMode {
    Inherit,
    Null,
    Pipe,
}

// std/io.blood
/// Reusable 64 KiB buffered standard-output writer over `std.bytes.Bytes` and `std.sys.Stdio`.
/// Flushes automatically once buffered bytes reach `cap`; call [[std.io.StdoutWriter.finish]] (or
/// [[std.io.StdoutWriter.flush]]) before exit to drain any remaining bytes.
#[derive(Clone, Debug)]
pub struct StdoutWriter {
    pub buf: Bytes,
    pub cap: u64,
}

// std/sys.blood
/// Where a child's stdout or stderr goes: kept in `Output` (`Capture`), dropped (`Null`),
/// written to the file at `path` (`File`), relative to the caller's directory rather than `cwd`,
/// or inherited from the caller (`Inherit`). `File` creates the file when missing and truncates an
/// existing regular file when `append` is `false` (the default), or opens in append mode without
/// truncating (`O_APPEND` on POSIX; `FILE_APPEND_DATA | SYNCHRONIZE` with `OPEN_ALWAYS` on Windows)
/// when `append` is `true`. Sending both streams to the same `File` path and `append` mode opens
/// it once, like `>log 2>&1` (or `>>log 2>&1`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stream {
    Capture,
    Null,
    /// Without `append`, an existing file can be emptied even if the program then fails to start.
    File {
        path: Str,
        append: bool,
    },
    Inherit,
    /// Redirects `stderr` to `stdout` (like `2>&1`). Only valid on `stderr`; using it on `stdout`
    /// fails `IoKind.Invalid`.
    MergeStdout,
}

// std/json/parse.blood
/// How JSON escape decoding handles an unpaired UTF-16 surrogate (`\uD800..\uDFFF`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surrogates {
    /// Replace each unpaired high or low surrogate with `U+FFFD` (RFC 8259 / `std.json.decode`).
    Replace,
    /// Refuse any unpaired high or low surrogate as invalid.
    Reject,
}
rt::shown_piece!(Surrogates);
impl std::fmt::Display for Surrogates {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Surrogates::Replace => f.write_str("Surrogates.Replace"),
            Surrogates::Reject => f.write_str("Surrogates.Reject"),
        }
    }
}

// std/sys/fs/os.blood
/// How hard a flush pushes the file's bytes out: `Ordered` lands the data blocks in a
/// crash-consistent order for a fraction of the stable flush's cost (Linux `fdatasync`,
/// macOS `F_BARRIERFSYNC`); `Stable` also pushes metadata through the drive's own cache
/// (Linux `fsync`, macOS `F_FULLFSYNC` — `std.os.sync`). A local edit asks `Ordered`;
/// a seal others may build on asks `Stable`.
#[derive(Clone, Copy, Debug)]
pub enum SyncMode {
    Ordered,
    Stable,
}

// std/tasks.blood
/// Sealed outcome-box handle: only `std.tasks` constructs a `TaskCell`, so no caller outside
/// `std.tasks` can forge a raw heap address into `Tasks.join`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskCell {
    pub addr: u64,
}

// std/test/temp_dir.blood
/// One temporary directory this process owns: the canonical `path` created and the canonical
/// `root` it was made under. The handle is `linear` so a caller cannot forget the tree: `close`
/// removes it, `close_quiet` removes it and drops any failure, and `keep` hands the path back.
/// Under `blood test`, the runner gives each native `HostEffectful` test a dedicated temporary root
/// (mode `0700` on POSIX via `TMPDIR`; inherited parent directory ACLs on Windows via
/// `TEMP`/`TMP`/`TMPDIR`) and removes it when the test finishes, so directories created under
/// [[tmp_root]] do not leak even if a failed `assert` or trap skips `defer`.
#[derive(Debug)]
pub struct TempDir {
    pub path: Str,
    pub root: Str,
}

// std/fs_ops.blood
/// A scratch file this process owns: `TempFile.create` opens it exclusively (`0o600`, `O_EXCL`,
/// `O_CLOEXEC` on POSIX) under `std.sys.temp_dir_for` with an unpredictable OS-entropy nonce from
/// `std.sys.Fs.temp_seed`. `linear`, so forgetting `close` (keep on disk) or `remove` (close and
/// unlink) is a check error, and double-close / write-after-close cannot compile.
#[derive(Debug)]
pub struct TempFile {
    pub path: Str,
    pub fd: Fd,
}

// std/time.blood
/// A time on a 24-hour clock, to the nanosecond, with no leap seconds; ordered chronologically and
/// shown as ISO 8601 `HH:MM:SS` (with trimmed `.frac` when `nano > 0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeOfDay {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub nano: u32,
}
impl rt::Hash for TimeOfDay {
    fn hash(&self) -> u64 {
        ((((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.hour))
            .wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.minute))
        .wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.second))
        .wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.nano))
        .wrapping_mul(0x0000_0100_0000_01b3)
    }
}

rt::shown_piece!(TimeOfDay);
/// Formats `x` as ISO 8601 `HH:MM:SS`, appending trimmed `.frac` when `x.nano > 0`.
impl std::fmt::Display for TimeOfDay {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        let mut buf: [u8; 24] = [0u8; 24];
        let end: u64 = rt::write_time_into(&mut buf, 0, *self);
        s.push_str(rt::raw_str_view(&buf[..end as usize]));
        f.write_str(&s)
    }
}

// std/rt/libc.blood
/// A C `timespec`: `{ time_t tv_sec; long tv_nsec; }`, two 64-bit integers on every supported
/// target.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Timespec {
    pub sec: i64,
    pub nsec: i64,
}

// std/time.blood
/// Wall-clock time as nanoseconds since 1970-01-01T00:00:00Z, ignoring leap seconds; negative
/// before it. Covers the years 1677 to 2262.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp {
    pub ns: i64,
}
rt::shown_piece!(Timestamp);
impl std::fmt::Display for Timestamp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Timestamp {{ ns: {} }}", self.ns)
    }
}
impl rt::Hash for Timestamp {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.ns)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/cli/lib.blood
/// A boolean flag that also accepts `--flag=true` and `--flag=false`, last occurrence winning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Toggle {
    pub on: bool,
}
rt::shown_piece!(Toggle);
impl std::fmt::Display for Toggle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Toggle {{ on: {} }}", self.on)
    }
}

// std/cli/lib.blood
/// Why parsing stopped. `message` is what the outcome prints: the help page, the version line,
/// the completion script, or the [[cli.render_error]] block of a refused line (rendered once,
/// when the line was refused). `usage` is the usage line of the command it happened in, and
/// `kind` carries the structured outcome, so a caller branches on facts instead of prose.
#[derive(Clone, Debug)]
pub struct Usage {
    pub message: Str,
    pub usage: Str,
    pub code: u8,
    pub kind: UsageKind,
}

// std/cli/lib.blood
/// Why parsing stopped, as data: the help tier `-h`/`--help`/`--help-all` asked for (`code` 0),
/// `--version` (`code` 0), the shell `--completions` asked for (`code` 0), or the [[cli.ParseError]]
/// that refused the line (`code` 2). The payload says what happened, so a caller never re-words a
/// message and every renderer reads the same facts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageKind {
    /// `-h` (`Short`), `--help` (`Long`) or `--help-all` (`All`); `message` is the page.
    Help(HelpLevel),
    /// `-V` or `--version`; `message` is the version line.
    Version,
    /// `--completions <SHELL>`; `message` is the script and `spec` is the tree it completes.
    Completion(Shell),
    /// A refused command line, rendered from `err` against `spec` in `spec.error_style`.
    Error(ParseError),
}
rt::shown_piece!(UsageKind);
impl std::fmt::Display for UsageKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UsageKind::Help(v0) => write!(f, "UsageKind.Help {{ level: {} }}", rt::Shown(v0)),
            UsageKind::Version => f.write_str("UsageKind.Version"),
            UsageKind::Completion(v0) => {
                write!(f, "UsageKind.Completion {{ shell: {} }}", rt::Shown(v0))
            }
            UsageKind::Error(v0) => write!(f, "UsageKind.Error {{ err: {} }}", rt::Shown(v0)),
        }
    }
}

// std/cli/lib.blood
/// A raw command-line argument in `argv[1..]` whose bytes are not valid UTF-8:
/// `index` is 1-based (`1` for `argv[1]`), `at` is the byte offset within that argument of the
/// first invalid byte (a continuation byte when a sequence breaks after its lead, or the
/// argument's length when it ends mid-sequence, where `byte` is 0), and `byte` is the byte at `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Utf8Error {
    pub index: u64,
    pub at: u64,
    pub byte: u8,
}
rt::shown_piece!(Utf8Error);
impl std::fmt::Display for Utf8Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Utf8Error {{ index: {}, at: {}, byte: {} }}",
            self.index, self.at, self.byte
        )
    }
}

// std/os/poll.blood
/// `struct utsname` room for both kernels' shapes: Linux writes six 65-byte fields (390
/// bytes) and Darwin five 256-byte ones (1280), so the buffer takes the larger and
/// [[std.os.uts_arch]] reads `machine` at that kernel's offset.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct UtsName {
    pub bytes: [u8; 1536],
}

// std/json/dom.blood
/// Any JSON value, for a tool that doesn't know the shape. An object keeps its members in the
/// order written, duplicates included (`keys[i]` names `values[i]`); a number keeps its exact text.
/// Equality is field for field, so member order and a number's exact text both count; [[std.Show]]
/// formats a value as its compact RFC 8259 JSON text (matching [[std.json.encode]]).
#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    Str(Str),
    List(Vec<Value>),
    Object { keys: Vec<Str>, values: Vec<Value> },
}
impl rt::deep::Hollow for Value {
    #[inline]
    fn hollow() -> Value {
        Value::Null
    }
}
impl rt::deep::Deep for Value {
    #[inline]
    fn has_children(&self) -> bool {
        match self {
            Value::List(y0_0) => !y0_0.is_empty(),
            Value::Object { values: y0_1, .. } => !y0_1.is_empty(),
            _ => false,
        }
    }
    fn unnest(&mut self, todo: &mut Option<Vec<Value>>) {
        match self {
            Value::List(y0_0) => {
                rt::deep::free_list(y0_0, todo);
            }
            Value::Object { values: y0_1, .. } => {
                rt::deep::free_list(y0_1, todo);
            }
            _ => {}
        }
    }
}
impl Drop for Value {
    #[inline]
    fn drop(&mut self) {
        if rt::deep::Deep::has_children(self) {
            rt::deep::free(self);
        }
    }
}
impl rt::deep::DeepCopy for Value {
    fn bare(&self) -> Value {
        match self {
            Value::Null => Value::Null,
            Value::Bool(a0) => Value::Bool(*a0),
            Value::Number(a0) => Value::Number(a0.clone()),
            Value::Str(a0) => Value::Str(a0.clone()),
            Value::List(_) => Value::List(Vec::new()),
            Value::Object {
                keys: a0,
                values: _,
            } => Value::Object {
                keys: a0.clone(),
                values: Vec::new(),
            },
        }
    }
    fn copy_children<'a>(
        &'a self,
        to: &'a mut Value,
        todo: &mut Option<Vec<rt::deep::Pair<'a, Value>>>,
    ) {
        match (self, to) {
            (Value::List(a0), Value::List(b0)) => {
                rt::deep::copy_list(a0, b0, todo);
            }
            (
                Value::Object {
                    keys: _,
                    values: a1,
                },
                Value::Object {
                    keys: _,
                    values: b1,
                },
            ) => {
                rt::deep::copy_list(a1, b1, todo);
            }
            _ => {}
        }
    }
}
impl Clone for Value {
    #[inline]
    fn clone(&self) -> Value {
        rt::deep::copy(self)
    }
}

// std/cli/lib.blood
/// Why a value's text doesn't read: the text, what was expected instead, and, when they differ,
/// the domain diagnostic to print verbatim (`"unknown encoding 'x'"`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValueError {
    /// The text that failed.
    pub text: Str,
    /// What the argument wanted (`"a number"`).
    pub expected: Str,
    /// A domain diagnostic, printed instead of `expected` when non-empty.
    pub detail: Str,
}
rt::shown_piece!(ValueError);
impl std::fmt::Display for ValueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ValueError {{ text: {}, expected: {}, detail: {} }}",
            self.text, self.expected, self.detail
        )
    }
}

// std/json/framer.blood
/// Where a framed top-level JSON value's bytes live. Pass to `Framer.value(chunk, span)` to read
/// the zero-copy `[u8]` slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueSpan {
    /// Value lay completely inside the chunk passed to `feed`/`feed_eof` at `chunk[from..to]`.
    Chunk { from: u64, to: u64 },
    /// Value spanned multiple chunks and is held in the framer's bounded carry buffer (`0..len`)
    /// until the next `feed`/`feed_eof`/`finish`/`reset`.
    Buffered(u64),
}
rt::shown_piece!(ValueSpan);
impl std::fmt::Display for ValueSpan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValueSpan::Chunk { from: v0, to: v1 } => {
                write!(f, "ValueSpan.Chunk {{ from: {}, to: {} }}", v0, v1)
            }
            ValueSpan::Buffered(v0) => write!(f, "ValueSpan.Buffered {{ len: {} }}", v0),
        }
    }
}

// std/bind/scalars.blood
/// Outcome of decoding one unsigned LEB128 varint from a byte slice via [[read_uleb128]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VarintStatus {
    /// Decoded `value` ending before offset `next` (`1..=10` bytes consumed).
    Ok { value: u64, next: u64 },
    /// Reached the end of the slice before seeing a terminating byte (high bit `0`).
    Truncated,
    /// Exceeded 64 bits (tenth byte was `> 1`, including any tenth-byte continuation bit).
    Overflow,
}
rt::shown_piece!(VarintStatus);
impl std::fmt::Display for VarintStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VarintStatus::Ok {
                value: v0,
                next: v1,
            } => write!(f, "VarintStatus.Ok {{ value: {}, next: {} }}", v0, v1),
            VarintStatus::Truncated => f.write_str("VarintStatus.Truncated"),
            VarintStatus::Overflow => f.write_str("VarintStatus.Overflow"),
        }
    }
}

// std/sys/signals.blood
/// What a child spawned now must not inherit from the open watchers, read under the process-wide
/// signal table lock [[std.sys.WatchedSpawn.hold]] takes and [[std.sys.WatchedSpawn.release]]
/// gives back around one `posix_spawn`, so no watcher opens or closes in between; a pipe that sets
/// its own `FD_CLOEXEC` after `pipe()` (Darwin) holds that same lock across the pipe and the flag,
/// so no child starts inside the window where the end would still be inheritable. Both sets are
/// `sigset_t` first words: `sigdef` holds the signals a Darwin watcher or an owning
/// [[std.sys.SigpipeGuard]] (on Linux and Darwin) set to `SIG_IGN` over a disposition that was not
/// `SIG_IGN` (`exec` keeps `SIG_IGN` but resets a caught handler, so the child gets `SIG_DFL`
/// either way), and `unblock` the signals a Linux watcher blocked over a mask its thread had left
/// clear, one a worker thread created after the opener inherits through `pthread_create` included.
/// A signal the process already ignored (`nohup`, inherited `SIG_IGN`, or permanent
/// [[std.sys.Process.ignore_sigpipe]]), or that the spawning thread blocked before its own watcher
/// for it opened, stays so in the child. Linear, so the lock is always given back; open or close
/// no watcher or `SigpipeGuard` while holding one.
#[derive(Debug)]
pub struct WatchedSpawn {
    pub tbl: u64,
    pub sigdef: u64,
    pub unblock: u64,
}

// std/time.blood
/// A day of the week, ordered Monday through Sunday.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}
rt::shown_piece!(Weekday);
impl std::fmt::Display for Weekday {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Weekday::Mon => f.write_str("Weekday.Mon"),
            Weekday::Tue => f.write_str("Weekday.Tue"),
            Weekday::Wed => f.write_str("Weekday.Wed"),
            Weekday::Thu => f.write_str("Weekday.Thu"),
            Weekday::Fri => f.write_str("Weekday.Fri"),
            Weekday::Sat => f.write_str("Weekday.Sat"),
            Weekday::Sun => f.write_str("Weekday.Sun"),
        }
    }
}
impl rt::Hash for Weekday {
    fn hash(&self) -> u64 {
        match self {
            Weekday::Mon => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
            Weekday::Tue => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
            Weekday::Wed => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
            Weekday::Thu => (0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3),
            Weekday::Fri => (0xcbf2_9ce4_8422_2325u64 ^ 4).wrapping_mul(0x0000_0100_0000_01b3),
            Weekday::Sat => (0xcbf2_9ce4_8422_2325u64 ^ 5).wrapping_mul(0x0000_0100_0000_01b3),
            Weekday::Sun => (0xcbf2_9ce4_8422_2325u64 ^ 6).wrapping_mul(0x0000_0100_0000_01b3),
        }
    }
}

// std/sys/process.blood
/// Whether executable lookup ([[std.sys.which]]) accepts only native binary executables or also
/// Windows scripts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WhichMode {
    /// Native executables only: strict Windows allowlist permitting ONLY `.exe` and `.com`
    /// (case-insensitive, after stripping trailing dots/spaces), rejecting `.bat`, `.cmd`, `.vbs`,
    /// `.js`, `.wsf`, `.msc`, `.txt`, and NTFS Alternate Data Streams (`:` after prefix).
    BinaryOnly,
    /// Also permits script extensions on Windows (while still rejecting NTFS Alternate Data
    /// Streams and CWD/relative `PATH` entries).
    AllowScripts,
}
rt::shown_piece!(WhichMode);
impl std::fmt::Display for WhichMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WhichMode::BinaryOnly => f.write_str("WhichMode.BinaryOnly"),
            WhichMode::AllowScripts => f.write_str("WhichMode.AllowScripts"),
        }
    }
}

// std/sys/pal/win/host.blood
/// Win32 `CONSOLE_SCREEN_BUFFER_INFO` (`<wincon.h>`, 22 bytes, 2-aligned), shared with `pkg/terminal`.
/// Visible viewport dimensions live in `srWindow` (`win_left..=win_right`, `win_top..=win_bottom`);
/// `size_x`/`size_y` (`dwSize`) is the scrollback buffer size and must NEVER be used as viewport rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct WinConsoleScreenBufferInfo {
    pub size_x: i16,
    pub size_y: i16,
    pub cur_x: i16,
    pub cur_y: i16,
    pub attrs: u16,
    pub win_left: i16,
    pub win_top: i16,
    pub win_right: i16,
    pub win_bottom: i16,
    pub max_x: i16,
    pub max_y: i16,
}
rt::shown_piece!(WinConsoleScreenBufferInfo);
impl std::fmt::Display for WinConsoleScreenBufferInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "WinConsoleScreenBufferInfo {{ size_x: {}, size_y: {}, cur_x: {}, cur_y: {}, attrs: {}, win_left: {}, win_top: {}, win_right: {}, win_bottom: {}, max_x: {}, max_y: {} }}",
            self.size_x,
            self.size_y,
            self.cur_x,
            self.cur_y,
            self.attrs,
            self.win_left,
            self.win_top,
            self.win_right,
            self.win_bottom,
            self.max_x,
            self.max_y
        )
    }
}

// std/sys/pal/win/host.blood
/// Win32 `INPUT_RECORD` (`<wincontypes.h>`, 20 bytes, 4-aligned), shared with `pkg/terminal`.
/// `d0..d3` hold the 16-byte `Event` union starting at byte offset 4:
/// - `KEY_EVENT (0x0001)`: `d0` = `bKeyDown`, `d1` low 16 = `wRepeatCount`, `d1` high 16 = `wVirtualKeyCode`,
///   `d2` low 16 = `wVirtualScanCode`, `d2` high 16 = `uChar.UnicodeChar`, `d3` = `dwControlKeyState`.
/// - `WINDOW_BUFFER_SIZE_EVENT (0x0004)`: `d0` low 16 = `dwSize.X`, `d0` high 16 = `dwSize.Y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct WinInputRecord {
    pub event_type: u16,
    pub pad: u16,
    pub d0: u32,
    pub d1: u32,
    pub d2: u32,
    pub d3: u32,
}
rt::shown_piece!(WinInputRecord);
impl std::fmt::Display for WinInputRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "WinInputRecord {{ event_type: {}, pad: {}, d0: {}, d1: {}, d2: {}, d3: {} }}",
            self.event_type, self.pad, self.d0, self.d1, self.d2, self.d3
        )
    }
}

// std/path.blood
/// Parsed Windows prefix geometry over a byte slice `b`:
/// - `b[0..prefix_end]` is the non-removable volume/prefix (`C:`, `\\server\share`, `\\?\C:`,
///   `\\?\UNC\server\share`, `\\.\COM1`, or empty for `Relative`/`Rooted`).
/// - `b[0..root_end]` includes the root separator immediately following the prefix (if any);
///   `b[root_end..]` holds the path components.
/// - `drive` is the ASCII-uppercased drive letter (`'A'..'Z'`) for drive prefixes, or `0u8`.
/// - `has_root` is true whenever `..` clamps at the prefix/root and the path is rooted/absolute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WinPrefix {
    pub kind: WinPrefixKind,
    pub prefix_end: u64,
    pub root_end: u64,
    pub drive: u8,
    pub has_root: bool,
}

// std/path.blood
/// Kind of leading Windows path prefix recognized by [[std.path.parse_win_prefix]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinPrefixKind {
    /// No prefix and not rooted (`foo\bar`, `.`, `""`).
    Relative,
    /// Rooted without drive or UNC (`\foo`, `/foo`, `\`, `/`).
    Rooted,
    /// Drive-relative (`C:`, `C:foo`).
    DriveRel,
    /// Drive-absolute (`C:\foo`, `C:/foo`).
    DriveAbs,
    /// UNC share (`\\server\share`, `//server/share`, or incomplete `\\server`).
    Unc,
    /// Verbatim drive (`\\?\C:\...` or `\\?\C:`).
    VerbatimDrive,
    /// Verbatim UNC (`\\?\UNC\server\share\...`).
    VerbatimUnc,
    /// Other verbatim (`\\?\Volume{...}\...` or `\\?\`).
    Verbatim,
    /// Device namespace (`\\.\COM1`, `\\.\pipe\name`, `//./...`, non-verbatim `\\?/...` / `//?/...`, bare `\\.` / `\\?`, and DOS device UNC prefixes `\\.\UNC\server\share`, `//./UNC/...`, `\\?/UNC/...`, `//?/UNC/...`).
    Device,
}

// std/sys/host.blood
/// A terminal's size in character cells and pixels, as `TIOCGWINSZ` answers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Winsize {
    pub rows: u16,
    pub cols: u16,
    pub x_pixels: u16,
    pub y_pixels: u16,
}
rt::shown_piece!(Winsize);
impl std::fmt::Display for Winsize {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Winsize {{ rows: {}, cols: {}, x_pixels: {}, y_pixels: {} }}",
            self.rows, self.cols, self.x_pixels, self.y_pixels
        )
    }
}

// std/bytes/cursor.blood
/// An owned, growable binary byte writer with explicit-endian append and in-place backpatch helpers.
#[derive(Clone, Debug)]
pub struct Writer {
    pub out: Bytes,
}

impl Default for Writer {
    #[inline]
    fn default() -> Writer {
        rt::Writer::new()
    }
}

impl PartialEq for Writer {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        rt::bytes::eq(&self.out, &other.out)
    }
}
impl Eq for Writer {}

// std/hash_fast.blood
/// wyhash, streaming: one multiply-fold per eight bytes, the bytes that do not fill a word kept
/// for `finish`, and the total length folded in at the end so a trailing zero stays part of the
/// key. This is wyhash's mixing core, not its one-shot function — the reference hashes a whole key
/// in one call and has no streaming form — so it is this library's own fast 64-bit hash, not
/// byte-equal to the reference's digest. Not for input an attacker picks.
#[derive(Clone, Copy, Debug)]
pub struct WyHash {
    pub acc: u64,
    pub word: u64,
    pub n: u64,
    pub len: u64,
}

// std/hash.blood
/// Streaming 64-bit xxHash (`XXH64`). `update` absorbs arbitrary byte slices; `finish`
/// returns the digest of everything added so far without consuming the hasher.
// Interleave `a..d` with scalar metadata so LLVM's SLP vectorizer does not emit 256-bit
// `vpmuludq` emulation for contiguous 4x`u64` lane loads/stores in `Xxh64.update`.
#[derive(Clone, Copy, Debug)]
pub struct Xxh64 {
    pub a: u64,
    pub seed: u64,
    pub b: u64,
    pub total: u64,
    pub c: u64,
    pub fill: u64,
    pub d: u64,
    pub buf: [u8; 32],
}

// std/json/parse.blood
/// Scalar termination context: top-level document / concatenated stream (`depth == 0`) versus
/// enclosed inside an array or object (`depth > 0`).
#[derive(Clone, Copy, Debug)]
pub enum ScalarDelim {
    TopDoc,
    InContainer,
}

// std/sys.blood
/// `struct tm` as `localtime_r` fills it, kept as words: nine `int`s, then `tm_gmtoff` at byte
/// 40 (word 5) and `tm_zone` at byte 48 on arm64 macOS and x86_64 Linux alike.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct CTm {
    pub words: [i64; 7],
}

// std/test/layers.blood
/// One test clock's reading and the amount each read adds.
#[derive(Clone, Copy, Debug)]
pub struct ClockTestState {
    pub ns: u64,
    pub step_ns: u64,
}

// std/sys/env.blood
#[derive(Clone, Copy, Debug)]
pub enum EnvPatchHit {
    Pass,
    Unset,
    Set(u64),
}

// std/sys/env.blood
/// One validated operation inside [[std.sys.EnvPatch]].
#[derive(Clone, Debug)]
pub enum EnvPatchOp {
    Set { key: Bytes, value: Bytes },
    Unset(Bytes),
}

impl PartialEq for EnvPatchOp {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        match self {
            EnvPatchOp::Set { key: ak, value: av } => match other {
                EnvPatchOp::Set { key: bk, value: bv } => {
                    rt::bytes::eq(ak, bk) && rt::bytes::eq(av, bv)
                }
                EnvPatchOp::Unset(..) => false,
            },
            EnvPatchOp::Unset(ak) => match other {
                EnvPatchOp::Unset(bk) => rt::bytes::eq(ak, bk),
                EnvPatchOp::Set { .. } => false,
            },
        }
    }
}
impl Eq for EnvPatchOp {}

// std/test/layers.blood
/// The environment, arguments and host name one `std.sys.Env.Test` answers from (uses
/// `EnvCase.host()`, matching the host platform: ASCII case-folding on Windows, exact elsewhere).
#[derive(Clone, Debug)]
pub struct EnvTestState {
    pub vars: EnvMap,
    pub args: Vec<Str>,
    pub raw_args: Vec<Bytes>,
    pub host: Str,
}

// std/test/memfs.blood
/// `MemFs` tree plus its inode-pinned virtual descriptor table under one `Mutex`.
#[derive(Clone, Debug)]
pub struct MemFsBox {
    pub tree: MemTree,
    pub fds: Vec<Option<SimFd>>,
    pub ranges: Vec<SimRangeLock>,
    /// The path each descriptor slot was opened at, kept after close so a stale descriptor's
    /// `IoError` still names the file it used to hold.
    pub slot_paths: Vec<Str>,
    pub ino: Map<Str, u64>,
    /// Each opened or hard-linked file's bytes, the only copy: its `tree.files` entries hold `[]`.
    pub files_by_id: Map<u64, Bytes>,
    pub mtime_by_id: Map<u64, i64>,
    pub clock_ns: i64,
    pub next_id: u64,
}

// std/test/memfs.blood
/// A mountable, in-process file system. Unlike a fresh `provide`, an
/// exchange preserves open file descriptions, unlinked files, inode
/// identities and locks, not just the visible directory tree.
#[derive(Debug)]
pub struct MemoryVolume {
    pub state: MemFsBox,
}

// std/sys/signals/test_layer.blood
/// The state behind one `std.sys.Signals.Test`: the id the next watcher takes, and the currently
/// open slots.
#[derive(Clone, Debug)]
pub struct SignalsTestState {
    pub next_id: u64,
    pub slots: Vec<SignalsTestSlot>,
}

// std/test/layers.blood
/// The state behind one `std.sys.Stdio.Capture`: the input still to hand out (`stdin` from `pos`
/// on), everything written to stdout and stderr, and whether descriptors read as terminals.
#[derive(Clone, Debug)]
pub struct StdioCaptureState {
    pub stdin: Vec<u8>,
    pub pos: u64,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub tty: bool,
}

// std/sys/fs/tree.blood
/// One candidate step inside `SystemFs.resolve`.
#[derive(Clone, Debug)]
pub enum LinkStep {
    Link(Str),
    NonUtf8,
    Plain,
    Missing,
}

// std/sys/fs/tree.blood
/// Decoded outcome of `readlink(2)` on a real symlink, keeping non-UTF-8 targets distinct from
/// kernel `EINVAL` ("not a symlink").
#[derive(Clone, Debug)]
pub enum LinkTarget {
    Text(Str),
    NonUtf8,
}

// std/sync/pinned.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pinned {}
rt::shown_piece!(Pinned);
impl std::fmt::Display for Pinned {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pinned {}")
    }
}

// std/path.blood
/// Incremental state for symlink-aware path resolution, shared by `std.sys.SystemFs` and
/// `std.r#test.MemFs` so every filesystem layer resolves `.`, `..` and symbolic links by one rule.
#[derive(Clone, Debug)]
pub struct ResolveWalk {
    pub flavor: PathFlavor,
    pub abs: bool,
    pub prefix: Str,
    pub prefix_has_sep: bool,
    pub resolved: Vec<Str>,
    pub queue: Vec<Str>,
    pub hops: u64,
}

// std/sys.blood
/// Sealed, non-copyable, thread-pinned token minted by [[std.sys.SystemProcess]] to authorize
/// native OS process spawning and signal-disposition changes in standalone `std.sys` helpers.
/// Private fields restrict construction to `std.sys` inside `std`, the default layout excludes it
/// from `@repr(C, union)` and FFI, and `std.Pinned` keeps it `!Portable` and `!Shareable`.
#[derive(Debug)]
pub struct NativeSpawnToken {
    pub _sealed: u8,
    pub _pin: Pinned,
}

// std/sys/signals/sigpipe.blood
/// Standard stream (stdout or stderr) selected by `SystemStdio` write paths and Darwin
/// `F_SETNOSIGPIPE` refcount slots.
#[derive(Clone, Copy, Debug)]
pub enum StdioOutput {
    Stdout,
    Stderr,
}

// std/sys/host.blood
/// A terminal's line discipline or console mode saved by `std.sys.Tty.raw_mode` and passed back
/// to `std.sys.Tty.restore`: 72 bytes (`[u64; 9]`), sized for Darwin's 72-byte `struct termios`
/// and large enough for Linux's 60-byte `struct termios` (36-byte kernel `TCGETS` payload) and
/// Windows's 4-byte `GetConsoleMode` mask (stored in `words[0]`). Only `std.sys.Tty.Live` reads
/// the words.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct TtyMode {
    pub words: [u64; 9],
}

// std/mem/mmap_table.blood
/// Why building, opening, or verifying an `MmapTable` failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MmapTableError {
    Truncated { have: u64, need: u64 },
    BadMagic,
    UnsupportedVersion(u32),
    BadReserved(u64),
    TooManyEntries(u64),
    SizeMismatch { have: u64, expected: u64 },
    BadFanout(u64),
    BadOffsets,
    ChecksumMismatch,
    DuplicateKey(u64),
}
rt::shown_piece!(MmapTableError);
impl std::fmt::Display for MmapTableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MmapTableError::Truncated { have: v0, need: v1 } => write!(
                f,
                "MmapTableError.Truncated {{ have: {}, need: {} }}",
                v0, v1
            ),
            MmapTableError::BadMagic => f.write_str("MmapTableError.BadMagic"),
            MmapTableError::UnsupportedVersion(v0) => {
                write!(f, "MmapTableError.UnsupportedVersion {{ version: {} }}", v0)
            }
            MmapTableError::BadReserved(v0) => {
                write!(f, "MmapTableError.BadReserved {{ value: {} }}", v0)
            }
            MmapTableError::TooManyEntries(v0) => {
                write!(f, "MmapTableError.TooManyEntries {{ count: {} }}", v0)
            }
            MmapTableError::SizeMismatch {
                have: v0,
                expected: v1,
            } => write!(
                f,
                "MmapTableError.SizeMismatch {{ have: {}, expected: {} }}",
                v0, v1
            ),
            MmapTableError::BadFanout(v0) => {
                write!(f, "MmapTableError.BadFanout {{ bucket: {} }}", v0)
            }
            MmapTableError::BadOffsets => f.write_str("MmapTableError.BadOffsets"),
            MmapTableError::ChecksumMismatch => f.write_str("MmapTableError.ChecksumMismatch"),
            MmapTableError::DuplicateKey(v0) => {
                write!(f, "MmapTableError.DuplicateKey {{ index: {} }}", v0)
            }
        }
    }
}

// std/mem/mmap_table.blood
/// Validated section layout of an `MmapTable` image (O(1) to construct, zero heap memory).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MmapTableHeader {
    pub count: u64,
    pub keys_off: u64,
    pub offsets_off: u64,
    pub values_off: u64,
    pub values_len: u64,
    pub total_len: u64,
}
rt::shown_piece!(MmapTableHeader);
impl std::fmt::Display for MmapTableHeader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "MmapTableHeader {{ count: {}, keys_off: {}, offsets_off: {}, values_off: {}, values_len: {}, total_len: {} }}",
            self.count,
            self.keys_off,
            self.offsets_off,
            self.values_off,
            self.values_len,
            self.total_len
        )
    }
}

// std/map/secure.blood
/// Keyed hash map defending untrusted-key workloads against algorithmic hash-flooding (HashDoS).
#[derive(Clone, Debug)]
pub struct SecureMap<K, V> {
    pub key: SipKey,
    pub keys: Vec<K>,
    pub values: Vec<V>,
    pub hashes: Vec<u64>,
    /// Power-of-two linear-probe table (`0` = empty, `(hash & SM_TAG_MASK) | (idx + 1)`).
    pub slots: Vec<u64>,
    /// One byte per slot, in step with `slots`: `SM_EMPTY`, or the occupant's [[sm_h2]]. The
    /// first `SM_GROUP` bytes repeat past the end (`slots.len() + SM_GROUP` bytes in all).
    pub ctrl: Vec<u8>,
}

// std/bigint.blood
/// The sign of a magnitude that is being assembled; zero is always `Pos`.
#[derive(Clone, Copy, Debug)]
pub enum Sign {
    Pos,
    Neg,
}

// std/bigint.blood
/// The bitwise operation a two's-complement pass applies.
#[derive(Clone, Copy, Debug)]
pub enum BitOp {
    And,
    Or,
    Xor,
}

// std/bytes/ops.blood
#[derive(Clone, Copy, Debug)]
pub enum NibbleStopMode {
    Match,
    NotMatch,
    MatchOr2,
}

// std/ffi/cfn.blood
#[repr(transparent)]
pub struct CFn<F> {
    pub addr: u64,
    pub marker: std::marker::PhantomData<(F,)>,
}
impl<F> Clone for CFn<F> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<F> Copy for CFn<F> {}
impl<F> std::fmt::Debug for CFn<F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CFn").field("addr", &self.addr).finish()
    }
}

// std/hash_fast.blood
/// FNV-1a as a hasher: `write` continues the hash, so `finish` is what `fnv1a` answers for the
/// same bytes and a table that stores FNV-1a digests keeps finding them.
#[derive(Clone, Copy, Debug)]
pub struct Fnv64 {
    pub h: u64,
}

// std/json/cursor.blood
/// Zero-allocation, zero-copy streaming JSON scanner and navigator over a borrowed `[u8]` slice.
///
/// Every navigation, lookup, skipping, and primitive decoding operation strictly validates
/// RFC 8259 (UTF-8, escapes, number grammar, container nesting up to `std.json.MAX_DEPTH`)
/// and performs zero heap allocations. Like `std.json.decode` (`std.json.Surrogates.Replace`),
/// `Cursor` accepts unpaired UTF-16 surrogate escapes (`\uD800`..`\uDFFF`), and
/// [[std.json.Cursor.as_str]] decodes them to `U+FFFD`; use [[std.json.Pull.with_surrogates]]
/// with `.Reject` to refuse them.
///
/// ### Value boundary contract (`depth == 0` vs `depth > 0`)
/// All `Cursor` operations (`kind`, `skip_value`, `raw`, `as_null`, `as_bool`, `as_i64`, `as_u64`,
/// `as_f64`, `as_str`, `as_str_raw`, `field`, `get_field`, `opt_field`, `opt_*`, `*_or`, `index`,
/// `next_elem`, `next_field`, and `next_doc`) enforce one shared delimiter rule determined by
/// `depth`:
/// - **Top level (`depth == 0`):** supports single RFC 8259 documents, NDJSON, and concatenated
///   JSON streams. Self-delimiting values (`{...}`, `[...]`, `"..."`) end at their closing
///   delimiter; non-self-delimiting scalars (`null`, `true`, `false`, numbers) must be followed
///   by EOF, RFC 8259 whitespace, or the opening byte of a self-delimiting value (`{`, `[`, `"`).
///   Container delimiters (`,`, `]`, `}`, `:`) and fused scalars (`123true`, `null0`) are rejected.
/// - **Inside containers (`depth > 0`):** non-self-delimiting scalars must be followed by EOF,
///   RFC 8259 whitespace, or a container delimiter (`,`, `]`, `}`); adjacent `{`, `[`, `"`
///   without a comma separator are rejected.
#[derive(Clone, Copy, Debug)]
pub struct Cursor<'a> {
    pub src: &'a [u8],
    pub at: u64,
    pub depth: u64,
    pub state: CursorState,
    /// When true, `src` is one strictly validated RFC 8259 value with no leading or trailing
    /// whitespace, respecting `std.json.MAX_DEPTH` from `depth`.
    pub valid: bool,
}

// std/json/cursor.blood
#[derive(Clone, Copy, Debug)]
pub enum CursorState {
    Value,
    InArray,
    InObject,
    Done,
}

// std/json/framer.blood
#[derive(Clone, Copy, Debug)]
pub enum ScanStep {
    Done(u64),
    More,
    Bad { at: u64, reason: FramerError },
}

// std/json/parse.blood
/// One decoded JSON backslash escape: its Unicode scalar `cp` and the byte offset `next` past it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedEscape {
    pub cp: u32,
    pub next: u64,
}
rt::shown_piece!(DecodedEscape);
impl std::fmt::Display for DecodedEscape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "DecodedEscape {{ cp: {}, next: {} }}",
            self.cp, self.next
        )
    }
}

// std/json/emit.blood
/// Options for pretty-printing JSON (`std.json.encode_pretty_with`, `std.json.format_pretty_with`).
#[derive(Clone, Copy, Debug)]
pub struct PrettyOptions {
    /// Spaces per nesting level (default 2, clamped to `std.json.MAX_PRETTY_INDENT`).
    /// `0` still breaks lines without leading spaces.
    pub indent: u64,
    /// Maximum formatted bytes to emit; `0` applies a safe input-scaled default capped at
    /// `std.json.DEFAULT_MAX_PRETTY_OUTPUT` (`min(64 MiB, raw.len() * 32 + 65_536)`).
    pub max_output: u64,
    /// Escape non-ASCII Unicode scalars (`>= U+0080`) in object keys and string values as lowercase
    /// `\uXXXX` or UTF-16 surrogate pairs (matching `PutStrOptions.escape_non_ascii`; ASCII bytes,
    /// including DEL `0x7f` and existing escape sequences, stay unchanged).
    pub escape_non_ascii: bool,
}

// std/json/parse.blood
/// Result of validating one quoted JSON string: `end` is the byte offset past its closing `"`,
/// and `has_escape` is true when the body contains at least one backslash escape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StringSpan {
    pub end: u64,
    pub has_escape: bool,
}
rt::shown_piece!(StringSpan);
impl std::fmt::Display for StringSpan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "StringSpan {{ end: {}, has_escape: {} }}",
            self.end, self.has_escape
        )
    }
}

// std/sys/fs/stat.blood
/// The directory offset `std.sys.FsSys.getdirentries` keeps between calls (`long *basep`).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct DirSeek {
    pub pos: i64,
}

// std/os/fd/pin_pool.blood
#[derive(Clone, Debug)]
pub struct DirPinInner {
    pub pool_id: u64,
    pub slots: Vec<DirPinSlot>,
    pub free_list: Vec<u32>,
    pub pinned: u32,
    pub budget: u32,
}

// std/os/fd/pin_pool.blood
#[derive(Clone, Copy, Debug)]
pub struct DirPinSlot {
    pub raw_fd: i32,
    pub refs: u32,
    pub inflight: u32,
    pub gen_: u32,
}

// std/os/poll.blood
/// The room 64 `epoll_event`s take: 768 bytes on x86_64, 1024 on aarch64, so the buffer is
/// always the larger and [[std.os.epoll_layout]] reads the kernel's own stride back.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct EpollEvents {
    pub words: [u32; 256],
}

// std/os/poll.blood
/// How one `epoll_event` sits in [[std.os.EpollEvents]], in 32-bit words: `stride` from one
/// event to the next, `data_at` the word holding `data`'s low half.
#[derive(Clone, Copy, Debug)]
pub struct EpollLayout {
    pub stride: u64,
    pub data_at: u64,
}

// std/os.blood
/// Darwin's `struct kevent64_s` (48 bytes, 8-aligned): one change or event for `kevent64`.
/// `filter` is a negative constant (`EVFILT_READ` = -1, `EVFILT_WRITE` = -2), never a bitmask.
/// `fflags`, `data` and `ext` default to zero, so a constructor names only what it sets.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Kevent64 {
    pub ident: u64,
    pub filter: i16,
    pub flags: u16,
    pub fflags: u32,
    pub data: i64,
    pub udata: u64,
    pub ext: [u64; 2],
}

// std/os/fd/limits.blood
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct RlimitBuf {
    pub cur: u64,
    pub max: u64,
}

// std/os.blood
/// One `struct pollfd` (8 bytes): the descriptor, the `POLL*` events wanted and the ones it
/// reported.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct PollFd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

// std/sys/fs/os.blood
/// The record `_NSGetExecutablePath` fills: the path's bytes, NUL-terminated. One flat fixed
/// array, because the C call wants a single `char *` out-buffer, and a flat record crosses as
/// one pointer (`std.sys.CStat` for `lstat` is the shape).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SelfBuf {
    pub bytes: [u8; 1024],
}

// std/path/os_path.blood
/// Split/separator plan shared by [[OsPath.join_in]] and [[OsPath.push_in]].
#[derive(Clone, Copy, Debug)]
pub struct OsJoinPlan {
    pub keep_base: u64,
    pub sep: u8,
    pub has_sep: bool,
    pub seg_start: u64,
}

// std/perf/epoch_lock.blood
/// What reading one epoch file found.
#[derive(Clone, Debug)]
pub enum ElockSeen {
    /// Pruned by a newer epoch's winner after the directory was listed.
    Gone,
    /// Not a record this code writes for that epoch, so no live holder stands behind it.
    Corrupt,
    Found(EpochRecord),
}

// std/perf/epoch_lock.blood
/// What one epoch file holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpochRecord {
    pub epoch: u64,
    pub owner: Str,
    /// `std.sys.Clock` reading when the epoch was taken, last renewed, or released.
    pub since_ns: u64,
    pub state: EpochState,
}
rt::shown_piece!(EpochRecord);
impl std::fmt::Display for EpochRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "EpochRecord {{ epoch: {}, owner: {}, since_ns: {}, state: {} }}",
            self.epoch,
            self.owner,
            self.since_ns,
            rt::Shown(&self.state)
        )
    }
}

// std/perf/epoch_lock.blood
/// What one acquisition attempt found.
#[derive(Clone, Debug)]
pub enum ElockStep {
    Won(u64),
    Busy(EpochRecord),
    /// Another contender changed the directory between the read and the publish.
    Raced,
}

// std/perf/stats.blood
/// Tunables for [[analyze]]: at least 6 pairs, a 2% practical effect, and a quiet host
/// (`IQR <= 10%`, `MAD <= 8%`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VerdictConfig {
    /// Percentile-bootstrap resamples. `2000` gives a stable 2.5/97.5 percentile pair; `0`
    /// names that default rather than a single degenerate draw.
    pub bootstrap_resamples: u64,
    /// Two-sided confidence in thousandths (`950` = 95%); `0` names `950` and anything past
    /// [[MAX_CONFIDENCE_PERMILLE]] clamps to it.
    pub confidence_permille: u32,
    /// Smallest relative speedup worth crowning, in thousandths (`20` = 2%).
    pub min_effect_permille: u32,
    /// Fewest usable pairs before any verdict other than `InsufficientSamples`.
    pub min_samples: u64,
    /// Largest `IQR / median` a quiet measurement may show.
    pub max_relative_iqr: f64,
    /// Largest `MAD / median` a quiet measurement may show.
    pub max_relative_mad: f64,
    /// Largest gap between neighbouring sorted ratios that still reads as one population.
    pub max_relative_gap: f64,
}
rt::shown_piece!(VerdictConfig);
impl std::fmt::Display for VerdictConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "VerdictConfig {{ bootstrap_resamples: {}, confidence_permille: {}, min_effect_permille: {}, min_samples: {}, max_relative_iqr: {}, max_relative_mad: {}, max_relative_gap: {} }}",
            self.bootstrap_resamples,
            self.confidence_permille,
            self.min_effect_permille,
            self.min_samples,
            rt::Shown(&self.max_relative_iqr),
            rt::Shown(&self.max_relative_mad),
            rt::Shown(&self.max_relative_gap)
        )
    }
}

// std/perf/stats.blood
/// One paired timing observation from an interleaved ABBA (or ABBA/BAAB) run: the candidate and
/// baseline elapsed nanoseconds measured next to each other, so drift cancels inside the pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sample {
    /// Candidate (A) elapsed nanoseconds for this pair.
    pub candidate_ns: u64,
    /// Baseline (B) elapsed nanoseconds for the same pair.
    pub baseline_ns: u64,
}
rt::shown_piece!(Sample);
impl std::fmt::Display for Sample {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Sample {{ candidate_ns: {}, baseline_ns: {} }}",
            self.candidate_ns, self.baseline_ns
        )
    }
}

// std/perf/stats.blood
/// One slot in a palindromic ABBA schedule (`blood profile --against` and `bbench`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AbbaSlot {
    pub round: u64,
    pub index: u64,
}
rt::shown_piece!(AbbaSlot);
impl std::fmt::Display for AbbaSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "AbbaSlot {{ round: {}, index: {} }}",
            self.round, self.index
        )
    }
}

// std/sim/fs.blood
/// What one [[std.sim.sim_fs_cut_sweep]] learned: how many mutating edges the baseline run
/// produced, how many crash checks ran (`CUT_CRASH_SEEDS * (1 + 2 * edges)` for a passing
/// baseline: every seed in `0..CUT_CRASH_SEEDS` after completion and on each side of every edge,
/// or `0` if the baseline failed), whether every recovery held, and the first cut that did not.
#[derive(Clone, Copy, Debug)]
pub struct CutSweep {
    pub edges: u64,
    pub checks: u64,
    pub passed: bool,
    pub baseline_ok: bool,
    pub first_bad_at: u64,
    pub first_bad_before: bool,
}

// std/sim/fs.blood
// In-memory path tree backing `SimFs` and delegated to by the in-memory FS test helpers.
/// In-memory file system for deterministic tests: files, directories (`"/"` and `"."` exist
/// initially) and symlinks. A test owns its `MemTree` and mutates it through the `mem_tree` fns'
/// `mut fs` argument; no layer holds it.
#[derive(Clone, Debug)]
pub struct MemTree {
    pub files: Map<Str, Vec<u8>>,
    pub dirs: Set<Str>,
    pub links: Map<Str, Str>,
}

// std/sim/fs.blood
/// An unlanded atomic exchange linking both exchanged inodes and both parent directories so a
/// partial-directory sync or crash lands both halves and reconciles both directories together.
#[derive(Clone, Debug)]
pub struct SimExchange {
    pub id_a: u64,
    pub id_b: u64,
    pub dir_a: Str,
    pub dir_b: Str,
    pub seq: u64,
}

// std/sim/fs.blood
/// An open descriptor: the inode it opened (it outlives its path), whether it is a directory, the
/// path it was opened at as a label, its cursor and a non-append write's, and its inode-keyed lock.
#[derive(Clone, Debug)]
pub struct SimFd {
    pub path: Str,
    pub id: u64,
    pub dir: bool,
    pub pos: u64,
    pub how: OpenHow,
    pub lock: SimLock,
}

// std/sim/fs.blood
/// Whether landing a directory entry during sync/crash also promotes live modification timestamps.
#[derive(Clone, Copy, Debug)]
pub enum SimMtimeMode {
    Sync,
    Skip,
}

// std/sim/fs.blood
/// An unlanded same-parent rename tracking the current live alias `cur` back to a durable (or
/// barrier-visible) origin `from` of the same inode `id`, kept out of `pending` until flushed
/// by a cross-parent move, exchange, or sync promotion.
#[derive(Clone, Debug)]
pub struct SimOrigin {
    pub from: Str,
    pub cur: Str,
    pub id: u64,
    pub seq: u64,
}

// std/sim/fs.blood
/// A name moved across directories that neither has landed yet; a crash lands both sides together.
#[derive(Clone, Debug)]
pub struct SimRename {
    pub from: Str,
    pub id: u64,
    pub seq: u64,
    pub from_origin: bool,
    pub is_link: bool,
}

// std/slice.blood
/// Zero-sized dispatch tags selecting direct inlined `std.Ord.cmp` versus a caller closure inside
/// the shared sort implementation (`UseOrd` constant-folds away the closure branch at compile time).
pub struct UseOrd<T> {
    pub marker: std::marker::PhantomData<(T,)>,
}
impl<T> Clone for UseOrd<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for UseOrd<T> {}
impl<T> std::fmt::Debug for UseOrd<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UseOrd").finish()
    }
}

// std/slice.blood
pub struct UseClosure<T> {
    pub marker: std::marker::PhantomData<(T,)>,
}
impl<T> Clone for UseClosure<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for UseClosure<T> {}
impl<T> std::fmt::Debug for UseClosure<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UseClosure").finish()
    }
}

// std/slice.blood
/// How the items already run, which decides what a sort has to do at all.
#[derive(Clone, Copy, Debug)]
pub enum SliceRun {
    /// Non-decreasing: nothing to do.
    Up,
    /// Non-increasing: one reversal, and the order is done.
    Down,
    /// Neither, so the items have to be partitioned.
    Broken,
}

// std/sys/process.blood
/// How far one child got: `Built` before `posix_spawn` starts it, `Spawned` while it runs, and
/// `Reaped` once `waitpid` reported how it ended. `pgid` stays `Some(pid)` on `Reaped` only when
/// the child led its own process group (`grouped`) and `kill(-pid, 0)` did not report `ESRCH`
/// right after reaping (meaning a descendant still held the group alive); it is cleared once
/// signalled.
#[derive(Clone, Copy, Debug)]
pub enum ChildPhase {
    Built,
    Spawned(SpawnPid),
    Reaped { exit: Exit, pgid: Option<i32> },
}

// std/rt/sync.blood
/// The token [[enter_blocking]] answers and [[exit_blocking]] consumes: the full 64-bit identity of
/// the pool page that issued it (`POOL_PAGE_GEN_OFF`, drawn once per page from the process-wide
/// `ROOT_UNIQUE_ID` counter), the issuing slot plus one (`0` = no token), and the slot's full 64-bit
/// blocking generation at issue time, always odd (`DQ_BLK_GEN` is odd exactly while a block is
/// outstanding). Plain words: `Copy`, zero allocation.
#[derive(Clone, Copy, Debug)]
pub struct BlockToken {
    pub page_id: u64,
    pub slot: u64,
    pub gen_: u64,
}

// std/sys/process.blood
/// One end of a pipe this run owns: `Open` with its raw descriptor while it is live, `Closed`
/// once nothing can read or write it, so a closed end is a state, not a `-1` sentinel.
#[derive(Clone, Copy, Debug)]
pub enum PipeEnd {
    Open(i32),
    Closed,
}

// std/sys/process.blood
/// Live completion progress updated as each child in `std.sys.run_batch_each` finishes.
/// `stopped_early` becomes `true` if the completion callback returns `false` to stop launching
/// further queued commands (already-running children still finish and are reaped cleanly).
#[derive(Clone, Debug)]
pub struct BatchProgress {
    pub total: u64,
    pub completed: u64,
    pub failed: u64,
    pub last_index: u64,
    pub stopped_early: bool,
    pub order: Vec<u64>,
}

// std/sys/process.blood
/// One child in the making: its `phase`, the spawn actions and the pipes it owns, so every stage
/// that fails leaves only what `abandon` closes and reaps, and its run `budget`. Each pipe end is
/// `Open` while this run holds its descriptor and `Closed` once it doesn't.
///
/// `actions_live` says this run's `posix_spawn_file_actions_init` succeeded, so a set is destroyed
/// only after a host call really made one: on Darwin the set is one pointer, and the destroy a
/// never-initialized set would get dereferences null.
#[derive(Clone, Copy, Debug)]
pub struct Child {
    pub actions: SpawnActions,
    pub actions_live: bool,
    pub out: PipeEnds,
    pub err: PipeEnds,
    pub phase: ChildPhase,
    pub budget: RunBudget,
    /// This run killed the child (`SIGKILL`) because its `budget` ran out, so the signal it is
    /// reaped with is this run's doing and not the kernel's (an OOM kill leaves it `false`).
    pub spent: bool,
    /// The child leads a process group of its own (a batch child), so a kill reaches every
    /// process it started through `kill(-pid)`.
    pub grouped: bool,
}

// std/sys/process.blood
#[derive(Clone, Copy, Debug)]
pub enum SpawnGroup {
    None,
    OwnGroup,
    Masked(SigSet),
    Raw {
        own_group: bool,
        reset_sigpipe: bool,
        detached: bool,
    },
}

// std/sys/process.blood
/// How `spawn_child` wires descriptor `0` in the child process without overloading `PipeEnd.Closed`.
#[derive(Clone, Copy, Debug)]
pub enum SpawnStdin {
    Inherit,
    Null,
    Pipe(i32),
}

// std/sys/poll.blood
/// One flag a [[std.sys.Poll]] registration can request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterestFlag {
    /// Wake when the descriptor can be read without blocking.
    Readable,
    /// Wake when the descriptor can be written without blocking.
    Writable,
    /// Request edge-triggered readiness (`EPOLLET`, `EV_CLEAR`): one event when the descriptor
    /// changes state, rather than one every turn while it stays ready.
    Edge,
}
rt::shown_piece!(InterestFlag);
impl std::fmt::Display for InterestFlag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InterestFlag::Readable => f.write_str("InterestFlag.Readable"),
            InterestFlag::Writable => f.write_str("InterestFlag.Writable"),
            InterestFlag::Edge => f.write_str("InterestFlag.Edge"),
        }
    }
}

// std/sys/process.blood
/// Both ends of one captured pipe as this run owns them, each `Open` until it is closed.
#[derive(Clone, Copy, Debug)]
pub struct PipeEnds {
    pub read: PipeEnd,
    pub write: PipeEnd,
}

// std/sys/poll.blood
/// One ready descriptor, as `wait` reports it: its token, and which of the four readinesses it
/// came back with. A hangup usually reads as `readable` too, because a read of a closed peer
/// returns `0` at once rather than blocking. With [[std.sys.Poll.Live]], `error` sets `readable` and
/// `writable` too, and on macOS one `wait` can return two events for a token, one for reading and
/// one for writing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PollEvent {
    pub token: Token,
    pub readable: bool,
    pub writable: bool,
    pub hangup: bool,
    pub error: bool,
}
rt::shown_piece!(PollEvent);
impl std::fmt::Display for PollEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "PollEvent {{ token: {}, readable: {}, writable: {}, hangup: {}, error: {} }}",
            rt::Shown(&self.token),
            self.readable,
            self.writable,
            self.hangup,
            self.error
        )
    }
}

// std/sys/poll.blood
/// An owned readiness queue: the kernel's queue descriptor in `fd`, or [[std.sys.MOCK_QUEUE]] for
/// [[std.sys.Poll.Test]], which keeps its registrations in `regs`. Every op
/// takes it `mut` and `close` spends it, so one queue has one owner and a handle used after its
/// close fails. `wake_cell` is allocated lazily on the first [[std.sys.Poller.waker]] call or the
/// first blocking wait in a live task scope (`0` otherwise, so a queue that needs neither pays
/// nothing for it).
#[derive(Debug)]
pub struct Poller {
    pub fd: i32,
    pub shape: EpollShape,
    pub regs: Vec<PollReg>,
    /// kqueue EV_ADD replaces an existing filter, unlike EPOLL_CTL_ADD.
    pub darwin_regs: Map<i32, PollReg>,
    /// Mock: how many waits this handle has served, and the timeout the last one was asked for.
    pub waits: u64,
    pub last_timeout: Option<u64>,
    /// Mock: opaque tag stored via [[std.sys.test_poll_set_tag]] (cleared on close).
    pub test_tag: Option<u64>,
    /// Heap-pinned refcounted wake state (`0` until a Waker or a scoped blocking wait needs it).
    pub wake_cell: u64,
    /// Linux wait syscall choice (`Pwait2` latched to `WaitMs` on `ENOSYS` / `EPERM`, or `WaitMs`
    /// from the start on Android before API 35).
    pub wait_mode: LinuxWaitMode,
    /// Windows `WSAPoll` native pollfd array and parallel metadata (pre-allocated/mutated only on
    /// `register`/`modify`/`deregister`/`waker`, zero allocations on warm `wait`; empty on POSIX/mock).
    pub win_fds: Vec<WsaPollFd>,
    pub win_meta: Vec<WinPollMeta>,
    pub win_cursor: u64,
    /// Whether the last kernel wait was cut short by a signal (`EINTR` / `WSAEINTR`).
    pub interrupted: bool,
    /// Total nanoseconds of finite kernel-wait slices (or a Windows empty-set sleep) and completed
    /// bounded stalled-clock naps in the last `Poll.Live.wait`, clamped to a finite `timeout_ns`
    /// and retained only when the wait finishes cleanly with no events. Suppressed wakes and closed
    /// sockets add no credit; `.None` when no slice or nap completed or the wait ended with events,
    /// `EINTR`, an error, or a cancelled blocking wait.
    pub timed_out_ns: Option<u64>,
}

// std/sys/process.blood
/// A run's budget: the monotonic clock when the child spawned (`started`), and the nanoseconds
/// it may run for (`limit_ns`, `0` for no limit).
#[derive(Clone, Copy, Debug)]
pub struct RunBudget {
    pub started: u64,
    pub limit_ns: u64,
}

// std/sys/poll.blood
/// What a ready event names back: the tag the caller registered its descriptor under, unchanged
/// through the kernel, so a program tells a listener, a timer and a client apart without a map
/// beside the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub raw: u64,
}
rt::shown_piece!(Token);
impl std::fmt::Display for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Token {{ raw: {} }}", self.raw)
    }
}

// std/sys/signals/sigpipe.blood
/// Independent write-spill slot for Windows interactive console UTF-8 reassembly so `stdout`,
/// `stderr`, and direct `win_write_handle` calls stay isolated even when sharing one `HANDLE`.
#[derive(Clone, Copy, Debug)]
pub enum WinConsoleWriteSlot {
    Stdout,
    Stderr,
    Handle,
}

// std/text/utf8.blood
/// The cursor `char_indices` returns: a borrowed `view str` of `s` and the byte where the next
/// scalar starts.
#[derive(Clone, Copy, Debug)]
pub struct CharIndices<'a> {
    pub s: &'a str,
    pub at: u64,
}

impl Iterator for CharIndices<'_> {
    type Item = (u64, u32);
    fn next(&mut self) -> Option<(u64, u32)> {
        let start: u64 = self.at;
        match {
            let s = self.s;
            rt::next_char_at(s, &mut self.at)
        } {
            Some(ch) => Some((start, ch)),
            None => None,
        }
    }
}

// std/text/utf8.blood
/// The cursor `chars` returns: a borrowed `view str` of `s` and the byte where the next scalar starts.
#[derive(Clone, Debug)]
pub struct Chars<'a> {
    pub s: &'a str,
    pub at: u64,
}

impl Iterator for Chars<'_> {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        {
            let s = self.s;
            rt::next_char_at(s, &mut self.at)
        }
    }
}

// std/text/float.blood
/// Rounding rule for fixed-point decimal formatting (`push_f{64,32}` and `push_f{64,32}_ties_even`).
#[derive(Clone, Copy, Debug)]
pub enum FixedRound {
    HalfAway,
    TiesEven,
}

// std/text/f64.blood
/// Whether a shortest spelling keeps the `.0` suffix of an integral value, or drops it.
#[derive(Clone, Copy, Debug)]
pub enum ShortestStyle {
    PointZero,
    Compact,
}

// std/sys/fs.blood
/// Which permission bits a copy gives the file it lands: the source's own `0o777` bits without
/// setuid, setgid or sticky (`Preserve`), or the `0o644` a newly created file gets (`Default`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyMode {
    Preserve,
    Default,
}

// std/sys/fs.blood
/// What a copy does when something already stands at the target path: replace it in one atomic
/// step, or fail `Exists` and leave it exactly as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyOverwrite {
    Replace,
    FailIfExists,
}

// std/sys/fs/stat.blood
/// The `struct dirent` field offsets of the build target's kernel, one place: `entry_type` and
/// the reader in this file index it. `d_reclen` sits at byte 16 on both targets; only Darwin
/// states the name's length (`d_namlen`), so `namlen_at` is `None` on Linux and
/// [[packed_namlen]] NUL-scans it.
#[derive(Clone, Copy, Debug)]
pub struct DirentLayout {
    pub rec_at: u64,
    pub namlen_at: Option<u64>,
    pub type_at: u64,
    pub name_at: u64,
}

// std/json/framer.blood
#[derive(Clone, Copy, Debug)]
pub struct StickyErr {
    pub at: u64,
    pub reason: FramerError,
}

// std/cli/spec.blood
/// One environment fallback sampled at a process entry point: the variable it came from and
/// its value. `decode` reads these instead of the environment, so it stays pure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvVal {
    pub name: Str,
    pub value: Str,
}
rt::shown_piece!(EnvVal);
impl std::fmt::Display for EnvVal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EnvVal {{ name: {}, value: {} }}", self.name, self.value)
    }
}

// std/cli/spec.blood
/// One unit of argv order per argument: `start[a]..start[a + 1]` indexes `order`, whose values
/// are hit positions. Built once in `O(|hits| + |args|)` so every `cli.texts`/`cli.internal.groups`/`cli.internal.pairs`
/// read is `O(|hits for that argument|)` instead of scanning every hit.
#[derive(Clone, Debug)]
pub struct HitIndex {
    pub start: Vec<u64>,
    pub order: Vec<u64>,
}

// std/sys/process/capture.blood
#[derive(Debug)]
pub struct PipeChildGuard {}

// std/sys/win_process/spawn.blood
/// Per-instance Win32 state embedded inside `std.sys.PipeChild` (zeroed on POSIX).
#[derive(Clone, Copy, Debug)]
pub struct WinPipeChild {
    pub iocp: u64,
    pub entries_ptr: u64,
    pub child: WinChild,
    pub stdin_pipe: WinWritePipe,
    pub active: bool,
}

// std/sys/win_process/spawn.blood
/// Per-instance Win32 state embedded inside `std.sys.ReadPipeChild` (zeroed on POSIX).
#[derive(Clone, Copy, Debug)]
pub struct WinReadPipeChild {
    pub iocp: u64,
    pub entries_ptr: u64,
    pub child: WinChild,
    pub active: bool,
    pub pending_err: u32,
}

// std/tasks.blood
#[derive(Debug)]
pub struct CancelHubSlot {
    pub inner: CancelHub,
}

// std/tasks.blood
/// A scope frame's seq/PRNG/live word. `@interior_mut`: every fiber in the scope writes it through
/// the atomic intrinsics below, so a `read` parameter of the frame is emitted mutable, never
/// `ptr noalias readonly`.
#[derive(Clone, Debug)]
pub struct ScopeCell {
    pub cell: u64,
}

// std/tasks.blood
#[derive(Clone, Copy, Debug)]
pub enum ScopeExit {
    Cancel,
    /// A parallel dispatch joins without cancelling at submission's end. Its
    /// subtree still inherits caller cancellation and can be woken on a trap.
    Drain,
}

// std/tasks.blood
/// `{ prev, cancel cell, live cell }`, written only through its address; `@interior_mut` so a
/// `read` parameter of one is never emitted `readonly`.
#[derive(Clone, Debug)]
pub struct ScopeNode {
    pub prev: ScopeCell,
    pub cancel_at: u64,
    pub live_at: u64,
}

// std/sim/fs.blood
/// One volatile write-order barrier recorded by `SyncAs(_, Ordered)` when `ordered_volatile` is
/// enabled: the global monotonic epoch, the live namespace snapshot at the barrier (upper bound if
/// a crash drops this barrier), and the directory path or file `(id, bytes)` flushed at the barrier.
#[derive(Clone, Debug)]
pub struct SimBarrier {
    pub epoch: u64,
    pub live: MemTree,
    pub ino: Map<Str, u64>,
    pub pending: Vec<SimRename>,
    pub pending_exchanges: Vec<SimExchange>,
    pub same_parent_origins: Vec<SimOrigin>,
    pub next_seq: u64,
    pub dir: Str,
    pub id: u64,
    pub bytes: Vec<u8>,
    pub mtime_by_id: Map<u64, i64>,
    pub dir_mtime: Option<i64>,
    pub mtime: Option<i64>,
}

// std/sim/fs.blood
/// One Open File Description byte-range lock held on a virtual descriptor in `SimFs`, kept
/// separate from whole-file `SimFd.lock`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimRangeLock {
    pub slot: u64,
    pub id: u64,
    pub start: u64,
    pub len: u64,
    pub exclusive: bool,
}

// std/sim/fs.blood
/// Byte span where `files_by_id[id]` may differ from `synced[id]` and every durable alias of
/// `id` in `disk.files`. Inodes absent from `SimFs.dirty_sync` copy in full on the next sync.
#[derive(Clone, Copy, Debug)]
pub enum SimSyncDirty {
    /// `synced[id]` and every durable alias match `files_by_id[id]` in length and bytes.
    Clean,
    /// Same length as `files_by_id[id]`; only `lo..hi` may differ (`lo <= hi <= len`).
    Range { lo: u64, hi: u64 },
    /// Prefix `0..lo` matches (`lo <= min(synced, live)`); `lo..` and length may differ.
    From(u64),
}

// std/cli/spec.blood
/// One argument of command `cmd`, read into the field `field`; `default` is the text read
/// when none was given, `form` says how argv names and consumes it, and `opts` carries the v2
/// keys that do not change how it is spelled.
#[derive(Clone, Debug)]
pub struct Arg {
    pub cmd: u64,
    pub field: Str,
    pub kind: Kind,
    pub help: Str,
    pub default: Option<Str>,
    pub form: ArgForm,
    pub value_name: Str,
    pub opts: ArgOptions,
    /// Section heading this argument is listed under (`""` = `Arguments` / `Options`).
    pub section: Str,
    /// Omitted from `-h` and `--help`, shown by `--help-all` and `man`.
    pub hidden: bool,
    /// Whether `-h` lists this argument at all (`false` defers its row to `--help`).
    pub short_help: bool,
    /// What a shell should offer as this argument's value: `""` (the `Value` type's
    /// `choices()`), `"files"`, `"dirs"`, `"none"`, or space-separated words.
    pub complete: Str,
    /// The spellings the value type accepts (`Value.choices()`), listed by help and completions.
    pub choices: Vec<Str>,
}

// std/cli/spec.blood
/// One command: its name, its line in its parent's help, its parent (itself for the root), and
/// whether it is `parent`'s unnamed default action (`root: true` on an enum variant).
#[derive(Clone, Debug)]
pub struct Cmd {
    pub name: Str,
    pub help: Str,
    pub parent: u64,
    pub is_default: bool,
    pub aliases: Vec<Str>,
    /// Omitted from `-h` and `--help`, shown by `--help-all` and `man` (`@cli.Command(hidden: true)`).
    pub hidden: bool,
}

// std/json/dom.blood
/// Copyable error cursor so container parsers return a register `u64` (`0` on error) with zero
/// 72 B `sret` or happy-path `Result` drop traffic.
#[derive(Clone, Copy, Debug)]
pub struct ValErr {
    pub pos: u64,
    pub stop: u64,
    pub kind: ValErrKind,
    /// The nesting ceiling this read was given: it rides along with the error cursor every
    /// container helper already threads, so the limit is one fact per read.
    pub cap: u64,
}

// std/json/dom.blood
#[derive(Clone, Copy, Debug)]
#[repr(u8)]
pub enum ValErrKind {
    None,
    DepthObj,
    DepthList,
    KeyType,
    Colon,
    ObjDelim,
    ListDelim,
    KeyStr,
    Elem,
}

// std/os/poll.blood
/// 128-byte buffer for Linux's `struct signalfd_siginfo` (`<sys/signalfd.h>`), read whole with one
/// `read`; `ssi_signo`, the `u32` at byte 0, is `words[0]`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SignalfdSiginfo {
    pub words: [u32; 32],
}

// std/sys/signals/posix.blood
/// One `EVFILT_SIGNAL` event off `kq`, waiting at most `timeout_ns`: `None` on a timeout or a
/// signal that ended the wait early, which the caller answers by waiting again.
#[derive(Clone, Copy, Debug)]
pub enum SignalWaitStep {
    Done(Option<Signal>),
    Retry,
}

// std/sys/signals/test_layer.blood
/// One live watcher a `std.sys.Signals.Test` answers for: its mock id, the signals it watches and
/// the ones still pending as mask bits, and the pending signals in arrival order. Closed slots are
/// swap-removed so memory stays proportional to live watchers.
#[derive(Clone, Debug)]
pub struct SignalsTestSlot {
    pub id: u64,
    pub watched: u8,
    pub pending: u8,
    pub queue: Vec<Signal>,
}

// std/sim/fs.blood
/// Sans-I/O validator for copying `from` to `to`, shared by `MemFs` (direct `MemTree` lookups)
/// and `SimFs` (through `std.sim.Disk`). Keeps empty/NUL/trailing-separator (`/` and `\`)
/// checks, non-file rejection, `FailIfExists`, hard-link self-copy detection, and resolved-path
/// self-copy detection in one place and one exact order.
#[derive(Clone, Debug)]
pub struct MemTreeCopy {
    pub fail_if_exists: bool,
    pub stage: MemTreeCopyStage,
    pub same_inode: bool,
}

// std/sim/fs.blood
/// Next lookup requested while validating a `MemTree` copy from `from` to `to`.
#[derive(Clone, Debug)]
pub enum MemTreeCopyNeed {
    Stat { is_to: bool, allow_missing: bool },
    Resolve(bool),
    Ready(Str),
}

// std/mem/mmap_table.blood
/// Byte location of a matched entry's value inside the table image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MmapTableValue {
    pub index: u64,
    pub off: u64,
    pub len: u64,
}
rt::shown_piece!(MmapTableValue);
impl std::fmt::Display for MmapTableValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "MmapTableValue {{ index: {}, off: {}, len: {} }}",
            self.index, self.off, self.len
        )
    }
}

// std/sort.blood
/// Key paired with its original `u32` slot index for cache-local stable sorting (`n <= u32.MAX`).
#[derive(Clone, Copy, Debug)]
pub struct KeyIdx32<K> {
    pub key: K,
    pub idx: u32,
}

impl<K: Ord> PartialOrd for KeyIdx32<K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<K: Ord> Ord for KeyIdx32<K> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        match self.key.cmp(&other.key) {
            Ordering::Equal => {
                if self.idx < other.idx {
                    Ordering::Less
                } else if self.idx > other.idx {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                }
            }
            ord => ord,
        }
    }
}

// std/json/framer.blood
#[derive(Clone, Copy, Debug)]
pub enum LitKind {
    True,
    False,
    Null,
}

// std/json/framer.blood
#[derive(Clone, Copy, Debug)]
pub enum NumPhase {
    AfterMinus,
    LeadingZero,
    IntDigits,
    AfterDot,
    FracDigits,
    AfterExp,
    AfterExpSign,
    ExpDigits,
}

// std/json/framer.blood
#[derive(Clone, Copy, Debug)]
pub enum StrPhase {
    Plain,
    Escape,
    Unicode(u8),
    Utf8 { need: u8, lo: u8, hi: u8 },
}

// std/json/parse.blood
/// Outcome of decoding one JSON backslash escape.
#[derive(Clone, Copy, Debug)]
pub enum EscapeOutcome {
    /// Decoded Unicode scalar value.
    Scalar(u32),
    /// Valid escape prefix interrupted by end of input.
    Incomplete,
    /// Malformed escape or disallowed unpaired surrogate.
    Invalid,
}

// std/json/parse.blood
/// How scanners report a valid RFC 8259 token prefix interrupted by end of input.
#[derive(Clone, Copy, Debug)]
pub enum TruncMode {
    /// Treat both malformed and incomplete tokens as invalid (public `std.json.lex` contract).
    Raw,
    /// Distinguish valid truncated prefixes from malformed input for value/key error reporting.
    AsEnd,
}

// std/json/parse.blood
/// Outcome of scanning one JSON string or number token.
#[derive(Clone, Copy, Debug)]
pub enum ScanOutcome {
    /// Byte offset immediately past the token.
    Complete(u64),
    /// Valid token prefix interrupted by end of input.
    Incomplete,
    /// Malformed token syntax, invalid UTF-8, or disallowed surrogate escape.
    Invalid,
}

// std/os/fd/statx.blood
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct LinuxStatfsBuf {
    pub f_type: i64,
    pub rest: [i64; 19],
}

// std/os/fd/cpath.blood
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct CNameStack256 {
    pub bytes: [u8; 256],
}

// std/os.blood
/// Executable, test-binary, and dynamic-library filename affixes plus the null device for one
/// target OS.
#[derive(Clone, Debug)]
pub struct OsNames {
    pub exe_suffix: &'static str,
    pub test_bin_suffix: &'static str,
    pub dll_prefix: &'static str,
    pub dll_suffix: &'static str,
    pub null_device: &'static str,
}

// std/path.blood
/// Stack-backed folded path components: `leading_dots` virtual `..` prefixes (always `0` when
/// absolute) followed by `count` non-`..` byte ranges `[lo, hi)` into the source string.
/// Invariant: when `count > 0`, live offsets sit as pairs `[lo, hi]` in `spill` iff
/// `spill.len() > 0`, otherwise packed `(lo << 32) | hi` inside `inline[0..count]`.
#[derive(Clone, Debug)]
pub struct Folded {
    pub inline: [u64; 32],
    pub spill: Vec<u64>,
    pub count: u64,
    pub bytes: u64,
    pub leading_dots: u64,
}

// std/perf.blood
/// Streaming line state for scanning `/proc/self/status` across 1 KiB chunks without allocating.
#[derive(Clone, Debug)]
pub struct ProcStatusScan {
    pub line: [u8; 128],
    pub len: u64,
    pub overflow: bool,
}

// std/sim/fs.blood
#[derive(Clone, Debug)]
pub struct MemTreeSnap {
    pub dirs: Vec<Str>,
    pub file_keys: Vec<Str>,
    pub file_data: Vec<Vec<u8>>,
    pub link_keys: Vec<Str>,
    pub link_targets: Vec<Str>,
}

// std/sim/fs.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimLock {
    Free,
    Shared,
    Exclusive,
}

// std/sim/fs.blood
#[derive(Clone, Copy, Debug)]
pub enum MemTreeLeafMode {
    Follow,
    NoFollow,
    NoFollowIgnoreSlash,
}

// std/sim/fs.blood
/// Result of opening a path inside a `MemTree` via [[std.sim.mem_tree_open]].
#[derive(Clone, Debug)]
pub struct MemTreeOpened {
    pub path: Str,
    pub id: u64,
    pub existed: bool,
    pub is_dir: bool,
    pub raw: i32,
}

// std/slice.blood
/// Zero-sized dispatch tags selecting bijective `RadixWord.to_radix` (unstable) versus canonical
/// `RadixWord.to_stable_radix` (collapsing `-0.0`/`+0.0` and all NaNs for stable float sorts) so
/// both pipelines share the single-pass histogram and skipped-lane LSD scatter code.
pub struct UseRadix<T> {
    pub marker: std::marker::PhantomData<(T,)>,
}
impl<T> Clone for UseRadix<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for UseRadix<T> {}
impl<T> std::fmt::Debug for UseRadix<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UseRadix").finish()
    }
}

// std/slice.blood
pub struct UseStableRadix<T> {
    pub marker: std::marker::PhantomData<(T,)>,
}
impl<T> Clone for UseStableRadix<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for UseStableRadix<T> {}
impl<T> std::fmt::Debug for UseStableRadix<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UseStableRadix").finish()
    }
}

// std/sys/fs.blood
/// Failure stage reported by [[std.sys.AtomicFile.commit_durable_staged]].
///
/// Variants split strictly across the `rename` boundary so callers know whether the target path
/// was already replaced:
/// - `Sync`, `Close`, and `Rename` fail before publication: the staging descriptor is closed, its
///   sibling temp file is removed (ignoring secondary errors), any existing target is untouched,
///   and `error` carries the target's display path.
/// - `SyncDir` fails after `rename` already replaced the target: the new file stays in place
///   (never unlinked), and `error` is the exact [[std.sys.IoError]] returned by
///   [[std.sys.Fs.sync_dir_os]].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AtomicCommitError {
    /// Flushing the staging descriptor (`Fs.sync`) failed before `rename`.
    Sync(IoError),
    /// Closing the staging descriptor (`Fs.close`) failed before `rename`.
    Close(IoError),
    /// Renaming the staging file over the target (`Fs.rename_os`) failed.
    Rename(IoError),
    /// Flushing the parent directory (`Fs.sync_dir_os`) failed after `rename` succeeded.
    SyncDir(IoError),
}
rt::shown_piece!(AtomicCommitError);
impl std::fmt::Display for AtomicCommitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AtomicCommitError::Sync(v0) => {
                write!(f, "AtomicCommitError.Sync {{ error: {} }}", rt::Shown(v0))
            }
            AtomicCommitError::Close(v0) => {
                write!(f, "AtomicCommitError.Close {{ error: {} }}", rt::Shown(v0))
            }
            AtomicCommitError::Rename(v0) => {
                write!(f, "AtomicCommitError.Rename {{ error: {} }}", rt::Shown(v0))
            }
            AtomicCommitError::SyncDir(v0) => write!(
                f,
                "AtomicCommitError.SyncDir {{ error: {} }}",
                rt::Shown(v0)
            ),
        }
    }
}

// std/sys/process.blood
/// Decoded child identity and termination status from [[std.sys.ProcSys.waitid]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaitIdInfo {
    pub pid: i32,
    pub exit: Exit,
}
rt::shown_piece!(WaitIdInfo);
impl std::fmt::Display for WaitIdInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "WaitIdInfo {{ pid: {}, exit: {} }}",
            self.pid,
            rt::Shown(&self.exit)
        )
    }
}

// std/sys/process.blood
/// POSIX `siginfo_t` buffer passed to [[std.sys.ProcSys.waitid]], 128 bytes and 8-byte aligned
/// (`sizeof(siginfo_t) == 128` on LP64 Linux, `104` on Darwin; `alignof == 8` on both).
/// `signo`, `errno_val`, and `code` sit at byte offsets `0`, `4`, and `8` on both targets.
/// LP64 Linux inserts a 4-byte pad at offset `12`, so `si_pid` and `si_status` sit at `word4`
/// (`16`) and `word6` (`24`) on Linux, versus `word3` (`12`) and `word5` (`20`) on Darwin.
/// Always zero-initialize with [[std.sys.WaitSigInfo.zero]] before calling `waitid`.
#[derive(Clone, Debug)]
#[repr(C)]
pub struct WaitSigInfo {
    pub signo: i32,
    pub errno_val: i32,
    pub code: i32,
    pub word3: i32,
    pub word4: i32,
    pub word5: i32,
    pub word6: i32,
    pub word7: i32,
    pub tail: [u64; 12],
}

// std/sys/process/linux_chdir.blood
#[derive(Clone, Copy, Debug)]
pub enum SpawnCwdMode {
    PosixSpawn,
    LinuxFork,
}

// std/sys/poll.blood
/// Which readiness a registration asks for: `std.sys.Interest.of(.Readable).with(.Edge)`.
///
/// Stored as a 1-byte [[std.Flags8]] over [[std.sys.InterestFlag]] so report-only flags
/// (`Hangup`, `Failed`) and unknown bits are unrepresentable. `Interest.empty()` is a valid value
/// for `EPOLL_CTL_DEL` and unwatched-slot sentinels, though backends reject empty or `Edge`-only
/// registrations with `EINVAL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interest {
    pub inner: Flags8<InterestFlag>,
}

// std/sys/poll.blood
/// Where one kernel event sits in the queue's event buffer, in 32-bit words: `stride` from one
/// event to the next and `data_word` the word holding `data`'s low half. `epoll` packs an entry
/// into 3 words on x86_64 and 4 (with a pad word before `data`) on arm64, so the queue records its
/// kernel's shape once at `open` and every wait reads sizes rather than asking `uname(2)` again.
/// `kqueue`'s `Kevent64` has one shape everywhere, so its queue leaves both zero.
#[derive(Clone, Copy, Debug)]
pub struct EpollShape {
    pub stride: u8,
    pub data_word: u8,
}

// std/sys/poll.blood
/// How a Linux [[std.sys.Poller]] waits on non-zero finite timeouts: nanosecond `epoll_pwait2`
/// (Linux >= 5.11), latching to `epoll_wait` (whole-millisecond ceiling) once if the kernel or
/// seccomp reports `ENOSYS` or `EPERM`. Android before API 35 starts at `WaitMs`, because its app
/// filter kills the process instead of reporting an error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinuxWaitMode {
    Pwait2,
    WaitMs,
}

// std/sys/poll.blood
/// A registration in a mock or Darwin poller. Only the mock supplies its own readiness bits.
#[derive(Clone, Copy, Debug)]
pub struct PollReg {
    pub fd: i32,
    pub token: Token,
    pub interest: Interest,
    pub ready: ReadySet,
}

// std/sys/pal/win/poll.blood
/// Parallel registration metadata stored beside `Poller.win_fds` on Windows (`win_fds[i]` <->
/// `win_meta[i]`). `is_wake` distinguishes the poller's private loopback wake socket by slot
/// identity rather than by `Token` value, so a user socket sharing the same `Token` is never
/// drained or misclassified as the waker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WinPollMeta {
    pub fd: i32,
    pub slot_gen: u32,
    pub token: Token,
    pub interest: Interest,
    pub is_wake: bool,
}
rt::shown_piece!(WinPollMeta);
impl std::fmt::Display for WinPollMeta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "WinPollMeta {{ fd: {}, slot_gen: {}, token: {}, interest: {}, is_wake: {} }}",
            self.fd,
            self.slot_gen,
            rt::Shown(&self.token),
            rt::Shown(&self.interest),
            self.is_wake
        )
    }
}

// std/sys/pal/win/net.blood
/// Win64 `WSAPOLLFD` (16 bytes, 8-byte aligned): 64-bit `SOCKET`, `SHORT events`, `SHORT revents`,
/// and explicit 4-byte trailing padding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct WsaPollFd {
    pub sock: u64,
    pub events: i16,
    pub revents: i16,
    pub pad: u32,
}
rt::shown_piece!(WsaPollFd);
impl std::fmt::Display for WsaPollFd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "WsaPollFd {{ sock: {}, events: {}, revents: {}, pad: {} }}",
            self.sock, self.events, self.revents, self.pad
        )
    }
}

// std/sys/win_process/argv_env.blood
/// Outcome of the unified Windows executable resolver ([[win_resolve_in_fs]]).
#[derive(Clone, Debug)]
pub enum WinResolveHit {
    Found(Str),
    Rejected,
    NotFound,
}

// std/unicode.blood
/// Carrying state of the UAX #29 GB3..GB13 grapheme walker shared by [[std.text.next_grapheme_bytes]]
/// and [[std.text.cluster_bounded]].
#[derive(Clone, Copy, Debug)]
pub struct GraphemeState {
    pub cls: u64,
    pub linked: bool,
    pub pict: bool,
    pub emoji: bool,
    pub ri: bool,
}

// std/sys/win_process/spawn.blood
/// Live Win32 child state owned by `win_run_child`, `WinBatchSlot`, or `WinPipeChild`.
#[derive(Clone, Copy, Debug)]
pub struct WinChild {
    pub h_process: u64,
    pub h_job: u64,
    pub job_iocp_attached: bool,
    pub pid: u32,
    pub out_pipe: WinReadPipe,
    pub err_pipe: WinReadPipe,
    pub budget: RunBudget,
    pub spent: bool,
    pub grouped: bool,
    pub process_exited: bool,
    pub exit_pending: bool,
    pub reaped: bool,
    pub exit: Exit,
}

// std/sys/win_process/spawn.blood
/// One parent-side overlapped write pipe (`PipeChild` stdin).
#[derive(Clone, Copy, Debug)]
pub struct WinWritePipe {
    pub handle: u64,
    pub block: u64,
    pub cap: u64,
    pub in_flight: bool,
}

// std/tasks.blood
/// Inline cancellation waker hub embedded in `ScopeFrame` (`0 B` heap).
/// Lock hierarchy is strictly top-down (`parent_hub.lock -> child_hub.lock`), and waiter link/unlink
/// acquires only its own `hub.lock`. `sibling_next` / `sibling_prev` doubly link it on its parent's
/// `children`, so a retiring scope unlinks in O(1).
#[derive(Debug)]
pub struct CancelHub {
    pub lock: ScopeCell32,
    pub owner: ScopeCell,
    pub linked: ScopeCell32,
    pub fired: ScopeCell32,
    pub cancel_at: ScopeCell,
    pub parent_hub_addr: u64,
    pub sibling_next: ScopeCell,
    pub sibling_prev: ScopeCell,
    pub children: ScopeCell,
    pub waiters: ScopeCell,
    /// Separate head for cooperative continuation waiters so they never mix with stack-intrusive
    /// `CancelWaitCore` nodes on `waiters` or require pointer tagging.
    pub coop_waiters: ScopeCell,
    pub recovery: ScopeNode,
    pub saved_cell: ScopeCell,
    pub saved_hub: ScopeCell,
    pub saved_mask: ScopeCell,
    pub meta: ScopeMeta,
    pub _pin: Pinned,
}

// std/cli/spec.blood
/// Normalized runtime form of an argument on a command: positional, value-taking named option,
/// or named flag/count. Illegal combinations from the attribute layer cannot reach parsing.
#[derive(Clone, Debug)]
pub enum ArgForm {
    Positional,
    Option {
        short: Option<Str>,
        long: Str,
        last_wins: bool,
        arity: u8,
        aliases: Vec<Str>,
    },
    Flag {
        short: Option<Str>,
        long: Str,
        negatable: bool,
        aliases: Vec<Str>,
        count: bool,
    },
}

// std/sys/signals/linux_tid.blood
/// Opaque pointer-sized carrier matching `std.rt.ThreadPtr` so `pthread_getspecific` /
/// `pthread_setspecific` share the exact LLVM `ptr` ABI with runtime declarations.
#[derive(Clone, Copy, Debug)]
pub enum LinuxSigTlsVal {
    Raw(u64),
}

// std/sim/fs.blood
/// Phase tracked inside [[std.sim.MemTreeCopy]].
#[derive(Clone, Debug)]
pub enum MemTreeCopyStage {
    TrailFrom,
    TrailTo,
    Src,
    Dst(u64),
    ResolveFrom,
    ResolveTo(Str),
    Done,
}

// std/os.blood
/// Non-null pointer handle to a NUL-terminated environment variable key (`<= 255`B stack buffer or `> 255`B `Arena`).
/// Crosses `extern service` as `ptr` (`declare ptr @getenv(ptr)` on both 64-bit and 32-bit targets).
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct EnvKeyPtr {
    pub addr: u64,
}

// std/sys/fs/stat.blood
/// How `read_dir_bulk_raw` classifies `DT_UNKNOWN` (`0`) dirents.
#[derive(Clone, Copy, Debug)]
pub enum UnknownEntry {
    StatFd,
    Defer,
}

// std/sort.blood
/// Key paired with its original `u64` slot index for slices longer than `std.u32.MAX`.
#[derive(Clone, Copy, Debug)]
pub struct KeyIdx64<K> {
    pub key: K,
    pub idx: u64,
}

impl<K: Ord> PartialOrd for KeyIdx64<K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<K: Ord> Ord for KeyIdx64<K> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        match self.key.cmp(&other.key) {
            Ordering::Equal => {
                if self.idx < other.idx {
                    Ordering::Less
                } else if self.idx > other.idx {
                    Ordering::Greater
                } else {
                    Ordering::Equal
                }
            }
            ord => ord,
        }
    }
}

// std/json/parse.blood
/// Expected UTF-16 range when validating a short (0..=3 hex digit) `\u` prefix at EOF.
#[derive(Clone, Copy, Debug)]
pub enum Hex4Role {
    Any,
    RejectLow,
    RequireLow,
}

// std/os/fd/dirent.blood
#[derive(Clone, Copy, Debug)]
pub enum RmByteEntry {
    Done,
    NotDir,
    Deferred,
}

// std/os/fd/dirent.blood
#[derive(Clone, Copy, Debug)]
pub struct RmChildSpan {
    pub off: u64,
    pub len: u16,
    pub dtype: u8,
}

// std/os/fd/dirent.blood
#[derive(Clone, Copy, Debug)]
pub enum RmDirHint {
    KnownDir,
    ProbeDir,
}

// std/os/poll.blood
/// One `struct epoll_event` as four 32-bit words, the shape the kernel reads through a
/// pointer: x86_64 copies 12 bytes (`events`, then `data`), aarch64 copies 16 (`events`, a pad
/// word, then `data`). [[std.os.ep_entry_for]] writes the words the host's kernel reads.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct EpollEntry {
    pub words: [u32; 4],
}

// std/sys/process.blood
/// One child in a `run_batch` window: its place in the batch's answer, the child, and what it
/// has written to its captured streams so far.
#[derive(Clone, Debug)]
pub struct BatchSlot {
    pub index: u64,
    pub child: Child,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}

// std/sys/process.blood
/// Outcome of one turn of `batch_step`.
#[derive(Clone, Debug)]
pub enum StepResult {
    Continue,
    Done,
    Failed(IoError),
}

// std/sys/process/linux_chdir.blood
#[derive(Clone, Copy, Debug)]
pub enum ForkStderr {
    Separate,
    MergeStdout,
}

// std/sys/poll/backend.blood
/// Re-wait and cancellation policy for [[system_wait_loop]].
#[derive(Clone, Copy, Debug)]
pub enum PollMode {
    /// Outside any task scope with no wake channel: slice only while a pool rescue slice is active;
    /// once it drops to `0`, finish with one direct [[system_wait]].
    Plain,
    /// Outside any task scope with a wake channel: re-wait after a drained stale cancellation
    /// signal, a suppressed concurrently closed socket, or a capped or early kernel timeout.
    Unscoped,
    /// Inside a live task scope: cap each kernel wait at `slice_ns` and stop once no longer live.
    Live(u64),
}

// std/sys/poll.blood
/// Which readiness conditions a [[std.sys.PollReg]] reports:
/// `std.sys.ReadySet.of(.Readable).with(.Hangup)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadySet {
    pub inner: Flags8<Ready>,
}

// std/sys/win_process/spawn.blood
/// One parent-side overlapped read pipe. `block` is a pinned `cell_alloc` allocation of
/// `WINP_OV_BYTES + READ_CHUNK` bytes (`OVERLAPPED` at `0..32`, read buffer at `32..`).
/// Invariant: `block` is never freed while `in_flight` is `true` (its handle may be closed after
/// bounded cancellation fails, leaving `block` intentionally leaked until the process exits).
#[derive(Clone, Copy, Debug)]
pub struct WinReadPipe {
    pub handle: u64,
    pub block: u64,
    pub in_flight: bool,
    pub closed_eof: bool,
}

// std/tasks.blood
#[derive(Clone, Debug)]
pub struct ScopeCell32 {
    pub cell: u32,
}

// std/tasks.blood
/// Stack-inline record registered on the pool page while a native scope is active (matches
/// `std.rt.SMETA_*` offsets; `0 B` heap per scope).
#[derive(Clone, Debug)]
#[repr(C)]
pub struct ScopeMeta {
    pub next: ScopeCell,
    pub live: ScopeCell,
    pub cancel: ScopeCell,
    pub hub: ScopeCell,
    pub boxes: ScopeCell,
    pub parent: ScopeCell,
    pub flags: ScopeCell,
    pub refs: ScopeCell,
    pub depth: ScopeCell,
}

// std/json/parse.blood
/// Whether a fractional-digit scan must consume at least one digit.
#[derive(Clone, Copy, Debug)]
pub enum FractionDigits {
    Required,
    Optional,
}

// std/json/dom.blood
/// Stack-only wire template for consecutive homogeneous objects inside a JSON array.
/// Caches up to 8 validated plain-ASCII keys (`len <= 5`, so `"<key>":` fits in one LE `u64`).
#[derive(Clone, Debug)]
pub struct KeyTmpl {
    pub words: [u64; 8],
    pub masks: [u64; 8],
    pub steps: [u8; 8],
    pub keys: [Str; 8],
    pub count: u8,
    pub state: u8,
}

// std/sys/fs/tree.blood
/// Classification of a removal path without touching disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemovePathKind {
    Valid,
    Empty,
    Invalid,
}

// std/sys/signals/sigpipe.blood
/// Pure refcount state for `std.darwin_stdio_nosigpipe_enter` / `exit`, shared privately inside
/// `std` so unit tests can exercise all transition paths on any OS without touching fd `1` or `2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StdioNosigpipeState {
    pub depth: u32,
    pub owned: bool,
}

// std/sort.blood
/// Layout of the sorted `(key, index)` slots in `done_p`.
#[derive(Clone, Copy, Debug)]
pub enum SortPairWidth {
    /// 8-byte slot holding `(key32 << 32) | idx32`.
    P32,
    /// 16-byte slot holding `key64` at `+0` and `idx32` at `+8`.
    P64,
}

// std/bytes/ops.blood
/// Byte order used by [[max_suffix]] when computing a critical factorization.
#[derive(Clone, Copy, Debug)]
pub enum SuffixOrder {
    Asc,
    Desc,
}

// std/json/parse.blood
#[derive(Clone, Copy, Debug)]
pub enum SkipExpect {
    Val,
    Key,
    AfterVal,
}

// std/json/emit.blood
#[derive(Clone, Copy, Debug)]
#[repr(u8)]
pub enum PrettyErrKind {
    None,
    Value,
    Key,
    Colon,
    DepthObj,
    DepthList,
    DelimObj,
    DelimList,
    Trailing,
    Budget,
}

// std/json/emit.blood
/// The three states of the single-pass formatter: a value, an object key, and what follows one.
#[derive(Clone, Copy, Debug)]
pub enum PrettyExpect {
    Val,
    Key,
    AfterVal,
}

// std/sys/poll/backend.blood
/// Raw Linux `syscall(2)` families gated against Android's app seccomp filter (`SIGSYS`).
/// Each variant owns one 2-bit slot in `RtRoot[ROOT_LINUX_SYSCALL_GATE]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinuxSyscallGate {
    /// `io_uring_setup`, `io_uring_enter`, and `io_uring_register` (absent from Bionic's filter).
    IoUring,
    /// `membarrier` (added to Bionic's common seccomp allowlist in API 29 / Android 10).
    Membarrier,
    /// `statx` (added to Bionic's `SYSCALLS.TXT` and `libc.so` in API 30 / Android 11).
    Statx,
}

// std/sys/process/capture/exit_wait.blood
/// Outcome of opening a [[ProcExitWaitState]] for a child pid.
#[derive(Clone, Copy, Debug)]
pub enum ProcExitOpen {
    /// Kernel watch registered (or `ESRCH` reported the child already exited); caller must
    /// re-probe `waitpid(WNOHANG)` once before blocking.
    ProbeFirst(ProcExitWaitState),
    /// Kernel watch unavailable; caller can proceed directly to the fallback sleep step.
    Ready(ProcExitWaitState),
}

// std/sys/process/capture/exit_wait.blood
/// Active state of a per-wait POSIX child-exit watcher.
#[derive(Clone, Copy, Debug)]
pub enum ProcExitWaitState {
    Unopened,
    Kqueue(i32),
    Pidfd(i32),
    Fallback(u64),
}

// std/sys/process/linux_chdir.blood
#[derive(Clone, Debug)]
pub struct ForkChildPlan {
    pub err_read: i32,
    pub err_write: i32,
    pub in_fd: i32,
    pub out_fd: i32,
    pub err_fd: i32,
    pub cwd_addr: u64,
    pub argv_addr: u64,
    pub envp_addr: u64,
    pub cand_addr: u64,
    pub cand_count: u64,
    pub search_path: bool,
    pub setsid: bool,
    pub setpgid: bool,
    pub sigdef_bits: u64,
    pub final_mask: SigSet,
}

// std/sys/process/linux_chdir.blood
#[derive(Debug)]
pub struct LinuxForkFds {
    pub null_in: i32,
    pub null_out: i32,
    pub null_err: i32,
    pub error_pipe: PipePair,
    pub in_fd: i32,
    pub out_fd: i32,
    pub err_fd: i32,
}

// std/os/poll.blood
/// Contiguous 8-slot `Kevent64` batch (`384` bytes, 8-aligned) passed by pointer to `kevent64`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct KeventBatch8 {
    pub items: [Kevent64; 8],
}

// std/os/poll.blood
/// Contiguous 64-slot `Kevent64` batch (`3072` bytes, 8-aligned) passed by pointer to `kevent64`,
/// matching Linux `epoll`'s 64-event wait batch.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct KeventBatch64 {
    pub items: [Kevent64; 64],
}

// std/os/poll.blood
/// The room 512 `epoll_event`s take: 6144 bytes on x86_64, 8192 on aarch64, so the buffer is
/// always the larger and [[std.os.epoll_layout]] reads the kernel's own stride back.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct EpollEvents512 {
    pub words: [u32; 2048],
}

// std/sys/poll/backend.blood
/// Remaining deadline and OS-timed sleep credit for one `Poll.Live` re-wait loop. `inner` is
/// `.None` for an unbounded wait (skipping clock reads and stalled-clock naps even during pool
/// rescue slicing). `served` sums genuine OS kernel timeouts and completed bounded stalled-clock
/// naps so outer callers such as `wait_any` do not multiply inner naps on a frozen clock.
#[derive(Clone, Copy, Debug)]
pub struct PollBudget {
    pub inner: Option<WaitBudget>,
    pub served: Option<u64>,
}

// std/sys/poll.blood
/// One readiness condition reported back by a mock or simulated poller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ready {
    /// The descriptor can be read without blocking.
    Readable,
    /// The descriptor can be written without blocking.
    Writable,
    /// The peer closed its side (`EPOLLRDHUP`/`EPOLLHUP`, `EV_EOF`).
    Hangup,
    /// The queue could not watch the descriptor (`EPOLLERR`, `EV_ERROR`).
    Failed,
}
rt::shown_piece!(Ready);
impl std::fmt::Display for Ready {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Ready::Readable => f.write_str("Ready.Readable"),
            Ready::Writable => f.write_str("Ready.Writable"),
            Ready::Hangup => f.write_str("Ready.Hangup"),
            Ready::Failed => f.write_str("Ready.Failed"),
        }
    }
}

// std/text/f64.blood
/// 64-byte-aligned wrapper for [[ZMIJ64_POW5]] so every 16-byte `(hi, lo_floor)` pair stays inside
/// one cache line (4 pairs per line, never splitting across a line boundary).
#[derive(Clone, Debug)]
#[repr(align(64))]
pub struct Zmij64Pow5Tbl {
    pub data: [u64; 1236],
}

// std/sys/fs/os.blood
/// Outcome of [[publish_rename_noreplace]]: keeps pre-syscall path validation errors (including
/// Windows `EINVAL`) strictly separate from unsupported-filesystem fallback signals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameNoReplaceOutcome {
    Renamed,
    Unsupported,
}

// std/sys/process/capture/exit_wait.blood
/// Outcome of one blocking wait step on a kernel child-exit descriptor.
#[derive(Clone, Copy, Debug)]
pub enum ProcExitStep {
    Ready,
    Timeout,
    Interrupted,
    Failed,
}

// std/sys/process/linux_chdir.blood
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct ForkPtr {
    pub addr: u64,
}

// std/os/poll.blood
/// 8-byte host-endian counter buffer for Linux `eventfd(2)` stack reads and writes (zero heap).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct EventFdBuf {
    pub value: u64,
}

// std/rt/futex.blood
/// What is left of one native timed wait. `last_now` is the latest time already charged: the
/// last clock reading, plus any sleep charged while the clock stood still, so a coarse clock that
/// ticks later never charges the same sleep twice.
#[derive(Clone, Copy, Debug)]
pub struct WaitBudget {
    pub rem: u64,
    pub last_now: u64,
    pub stalled_retries: u32,
}

// std/sys/process/linux_chdir.blood
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct ForkErrnoBuf {
    pub b0: u8,
    pub b1: u8,
    pub b2: u8,
    pub b3: u8,
}

// std/arena_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct TestItemId {
    pub raw: u32,
}

// std/arena_tests.blood
/// Custom 1-based `Ordinal`: valid IDs start at `raw = 1`; `raw = 0` is an invalid sentinel mapping to `u64.MAX`.
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct OneBasedId {
    pub raw: u32,
}

// std/bind/pack_tests.blood
/// A key whose `Ord` calls every pair `Less` while `Eq` compares `id`: an inconsistent pair a
/// program can still write, and the shape that made `Map`/`Set` unpack read past its own keys.
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct LooseKey {
    pub id: u64,
}

// std/btree/btree_tests.blood
/// Key whose `Ord` ignores `tag`, used to verify duplicate inserts keep the original key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct BTreeTaggedKey {
    pub key: u64,
    pub tag: u64,
}

// std/btree/btree_tests.blood
/// Zero-sized key where every value compares equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct BTreeUnitKey {}

// std/btree/btree_tests.blood
/// Non-Copy, non-Clone, non-Default heap-owning key to verify `BTreeSet.pop_first` and
/// `BTreeSet.pop_last` move keys out without extra trait bounds.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct BTreeOwnedKey {
    pub id: u64,
    pub text: Str,
}

// std/bytes_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub enum ParseOutcome {
    Ok,
    Overflow,
    Malformed(u64),
}

// std/bytes_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum CapCheck {
    Keep,
    Ignore,
}

// std/bytes_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum BufOp {
    PushByte,
    PushBytes,
    PushStrRange,
    Reserve,
    Clear,
    Truncate,
    Resize,
    Consume,
    CopyFrom,
    Zeroize,
    Set,
    CopyWithin,
}

// std/bytes_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum SpareOp {
    Push,
    Fill,
    PushBytes,
    PushXor,
    CopyWithin,
}

// std/bytes_tests.blood
// Test types
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum ByteOrder {
    Little,
    Big,
}

// std/bytes/set_tests.blood
/// Set occupancy classification for `check_set_against_oracle`.
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum SetKind {
    Empty,
    Partial,
    Full,
}

// std/derive_generic_tests.blood
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg(test)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub total: u64,
}
#[cfg(test)]
impl<T: rt::Hash> rt::Hash for Page<T> {
    fn hash(&self) -> u64 {
        ((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.items))
            .wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.total))
        .wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/derive_generic_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg(test)]
pub enum Either<L, R> {
    Left(L),
    Right(R),
}

// std/ffi/types.blood
/// C long (signed).
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct CLong {
    pub bits: i64,
}

// std/ffi/types.blood
/// C off_t: signed file offset.
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct COff {
    pub bits: i64,
}

// std/ffi/types.blood
/// C size_t: the unsigned pointer-width word.
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct CSize {
    pub bits: i64,
}

// std/ffi/types.blood
/// C ssize_t: the signed pointer-width word.
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct CSsize {
    pub bits: i64,
}

// std/ffi/types.blood
/// C unsigned long: the same word, read unsigned.
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
pub struct CULong {
    pub bits: i64,
}

// std/fs_ops.blood
/// One entry `std.fs_ops.walk_dir` found below the directory it started from: the full `path`,
/// whether it is a directory (`is_dir`), and how many components below the start it sits
/// (`depth`, 1 for a direct child). A symbolic link is an entry, never a directory to enter, so
/// a tree holding a link back to itself still walks once.
#[derive(Clone, Debug)]
pub struct WalkEntry {
    pub path: Str,
    pub is_dir: bool,
    pub depth: u32,
}

// std/fs_ops.blood
/// One walk's answer: `entries` in [[std.fs_ops.walk_dir]] order, and `skipped` — the child
/// directories the walk could not list (permission denied, or gone before it could be read) and
/// therefore did not descend into. `skipped` is empty for a walk that read everything.
#[derive(Clone, Debug)]
pub struct WalkReport {
    pub entries: Vec<WalkEntry>,
    pub skipped: Vec<Str>,
}

// std/heap/binary_heap_tests.blood
/// Non-Copy struct carrying an owned `str` payload and implementing ONLY `Ord` (no `Eq`, `Hash`,
/// `Default`, or `Show`), verifying minimal trait bounds on both `BinaryHeap` and `Reverse`.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct OrdOnly {
    pub rank: i64,
    pub tag: Str,
}

// std/hof_extra_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct MapKey {
    pub id: u64,
    pub tag: Str,
}

// std/hof_extra_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct MapVal {
    pub score: u64,
    pub note: Str,
}

// std/hof_extra_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct Item {
    pub id: u64,
    pub score: u64,
    pub label: Str,
}

// std/io.blood
/// A bounded streaming line reader over standard input. Needs only [[std.sys.Stdio]].
#[derive(Clone, Debug)]
pub struct StdinLineReader {
    pub core: LineBuf,
}

// std/io.blood
/// A linear bounded streaming line reader owning its [[std.os.Fd]]. Needs only [[std.sys.Fs]];
/// release via [[std.io.FdLineReader.close]], [[std.io.FdLineReader.close_quiet]], or recover
/// ownership of the descriptor via [[std.io.FdLineReader.into_fd]]. Because ownership of `fd`
/// stays linear inside the reader, use-after-close and recycled-descriptor reads are rejected at
/// compile time.
#[derive(Debug)]
pub struct FdLineReader {
    pub core: LineBuf,
    pub fd: Fd,
    pub label: Str,
}

// std/io.blood
/// A line whose body holds more bytes than `max`. A reader that fails `TooLong` drops its buffer
/// and reports `TooLong { max }` on every subsequent call without performing further I/O.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLong {
    pub max: u64,
}
rt::shown_piece!(TooLong);
impl std::fmt::Display for TooLong {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "TooLong {{ max: {} }}", self.max)
    }
}

// std/io.blood
/// Outcome of one non-blocking line read by [[std.io.FdLineReader.try_next_line_bytes]]: a complete
/// line body without its terminator (no UTF-8 check), `.NeedMore` when the non-blocking descriptor
/// has nothing ready right now with partial bytes kept for the next call, or `.Eof` at end of
/// input. Read failures and [[std.io.TooLong]] fail the call instead of returning a variant.
#[derive(Clone, Debug)]
pub enum LineRead {
    Line(Vec<u8>),
    NeedMore,
    Eof,
}

// std/io_tests.blood
/// Stream termination indicator for sans-I/O slice-to-slice transform tests.
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum StreamEnd {
    More,
    Eof,
}

// std/io.blood
/// Outcome of one sans-I/O streaming slice-to-slice transform step (encode, decode, escape, or
/// transcode) without allocating or performing OS I/O.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformStatus {
    Done,
    DestinationTooSmall,
    NeedMoreInput,
    InvalidInput,
}
rt::shown_piece!(TransformStatus);
impl std::fmt::Display for TransformStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransformStatus::Done => f.write_str("TransformStatus.Done"),
            TransformStatus::DestinationTooSmall => {
                f.write_str("TransformStatus.DestinationTooSmall")
            }
            TransformStatus::NeedMoreInput => f.write_str("TransformStatus.NeedMoreInput"),
            TransformStatus::InvalidInput => f.write_str("TransformStatus.InvalidInput"),
        }
    }
}

// std/io.blood
/// Progress reported by one sans-I/O streaming transform step: `read` input bytes consumed from
/// the source slice and `written` output bytes produced into the destination slice before `status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransformStep {
    pub status: TransformStatus,
    pub read: u64,
    pub written: u64,
}
rt::shown_piece!(TransformStep);
impl std::fmt::Display for TransformStep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "TransformStep {{ status: {}, read: {}, written: {} }}",
            rt::Shown(&self.status),
            self.read,
            self.written
        )
    }
}

// std/json_derive_tests.blood
// ---------------------------------------------------------------------------------------------
// `default: true`: a missing key comes from `std.Default.default()`, an explicit null does not.
// ---------------------------------------------------------------------------------------------
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct DefCfg {
    pub host: Str,
    pub port: u64,
}

// std/json_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum AllocCheck {
    Any,
    Zero,
}

// std/json/writer_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct BadUtf8 {}

// std/map/ordered_tests.blood
/// A key that always hashes the same, so every search walks one long chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct Jam {
    pub id: u64,
}
#[cfg(test)]
rt::shown_piece!(Jam);
#[cfg(test)]
impl std::fmt::Display for Jam {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Jam {{ id: {} }}", self.id)
    }
}

// std/map/secure_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct ZstSmKey {}

// std/math_tests.blood
// Reference vector tables
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum TrigFn {
    Sin,
    Cos,
}

// std/math_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum FloatClass {
    Finite,
    Infinite,
    Nan,
}

// std/math_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum LogOp {
    Log2,
    Log10,
}

// std/mem_tests.blood
#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[cfg(test)]
pub struct NoPad {
    pub a: u32,
    pub b: u32,
}
#[cfg(test)]
const _: () = assert!(
    size_of::<NoPad>() == size_of::<u32>() + size_of::<u32>(),
    "no padding"
);

// std/mem_tests.blood
#[derive(Clone, Copy, Debug)]
#[repr(align(16))]
#[cfg(test)]
pub struct Aligned {
    pub a: u8,
}

// std/mem_tests.blood
#[derive(Clone, Copy, Debug)]
#[repr(transparent)]
#[cfg(test)]
pub struct Wrapped {
    pub value: u64,
}

// std/mem_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct Track {
    pub name: Str,
    pub notes: Vec<Str>,
}

// std/mem_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct Ticket {
    pub id: u64,
}

// std/mem_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct Wallet {
    pub ticket: Ticket,
}

// std/mem_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct TicketSlot {
    pub ticket: Option<Ticket>,
}

// std/memdb_layer_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct KvTxErr {
    pub code: u64,
}

// std/meta/derive_array_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg(test)]
pub struct TaggedOid {
    pub raw: [u8; 20],
    pub tag: u32,
}
#[cfg(test)]
impl rt::Hash for TaggedOid {
    fn hash(&self) -> u64 {
        ((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.raw)).wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.tag))
        .wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/meta/derive_array_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg(test)]
pub struct Signed2 {
    pub vals: [i8; 2],
}
#[cfg(test)]
impl rt::Hash for Signed2 {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.vals)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/meta/derive_array_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg(test)]
pub struct Words3 {
    pub words: [u32; 3],
}
#[cfg(test)]
impl rt::Hash for Words3 {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.words)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/meta/derive_array_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg(test)]
pub struct Cube {
    pub cells: [[[u8; 1]; 2]; 2],
}
#[cfg(test)]
impl rt::Hash for Cube {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.cells)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/meta/derive_array_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg(test)]
pub struct Grid2 {
    pub cells: [[u8; 2]; 2],
}
#[cfg(test)]
impl rt::Hash for Grid2 {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.cells)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/meta/derive_array_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg(test)]
pub struct InnerKey {
    pub raw: [u8; 3],
}
#[cfg(test)]
impl rt::Hash for InnerKey {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.raw)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/meta/derive_array_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg(test)]
pub struct OuterKeys {
    pub keys: [InnerKey; 2],
}
#[cfg(test)]
impl rt::Hash for OuterKeys {
    fn hash(&self) -> u64 {
        (0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.keys)).wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/meta/derive_array_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg(test)]
pub enum Entry {
    Empty,
    Blob([u8; 4]),
    Tree([u8; 4]),
    Wide([u8; 8]),
}
#[cfg(test)]
impl rt::Hash for Entry {
    fn hash(&self) -> u64 {
        match self {
            Entry::Empty => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
            Entry::Blob(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3)
                ^ rt::Hash::hash(v0))
            .wrapping_mul(0x0000_0100_0000_01b3),
            Entry::Tree(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3)
                ^ rt::Hash::hash(v0))
            .wrapping_mul(0x0000_0100_0000_01b3),
            Entry::Wide(v0) => ((0xcbf2_9ce4_8422_2325u64 ^ 3).wrapping_mul(0x0000_0100_0000_01b3)
                ^ rt::Hash::hash(v0))
            .wrapping_mul(0x0000_0100_0000_01b3),
        }
    }
}

// std/meta/dispatch_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum FxErr {
    Dead,
    Quiet,
}

// std/meta/dispatch_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct Chorus {
    pub gain: u64,
    pub live: bool,
}

// std/meta/dispatch_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct Delay {
    pub ms: u64,
}

// std/meta/dispatch_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct Reverb {
    pub tail: u64,
}

// std/meta/dispatch_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum StepErr {
    Boom,
}

// std/meta/dispatch_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct StepBox {
    pub count: u64,
    pub last: u64,
}

// std/num_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg(test)]
pub struct UnitBox {
    pub unit: (),
    pub tag: u64,
}
#[cfg(test)]
impl rt::Hash for UnitBox {
    fn hash(&self) -> u64 {
        ((0xcbf2_9ce4_8422_2325u64 ^ rt::Hash::hash(&self.unit))
            .wrapping_mul(0x0000_0100_0000_01b3)
            ^ rt::Hash::hash(&self.tag))
        .wrapping_mul(0x0000_0100_0000_01b3)
    }
}

// std/option_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct OwnedNote {
    pub id: u64,
    pub body: Str,
    pub tags: Vec<u64>,
}

// std/option_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct Tok {
    pub n: u64,
}

// std/sys/pal/win/fs/mutate.blood
/// Which filesystem entry kinds may have `FILE_ATTRIBUTE_READONLY` stripped on retry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadonlyStripScope {
    NonDirectoryOnly,
    AllowDirectory,
}

// std/os/errno_gen.blood
/// The `strerror` text of one errno: one wording shared by every target, or Linux's wording
/// beside the wording macOS and Windows use.
#[derive(Clone, Debug)]
pub enum ErrnoText {
    Shared(Str),
    Linux { linux: Str, other: Str },
}

// std/os/sys_abi_tests.blood
/// The generated C did not compile: `msg` is the C compiler's own stderr, naming the drifted row.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct AbiDrift {
    pub msg: Str,
}
#[cfg(test)]
rt::shown_piece!(AbiDrift);
#[cfg(test)]
impl std::fmt::Display for AbiDrift {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AbiDrift {{ msg: {} }}", self.msg)
    }
}

// std/sys/dns.blood
/// Byte offsets of `struct addrinfo` / `ADDRINFOA` fields for a target OS.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddrInfoLayout {
    pub size: u64,
    pub flags_off: u64,
    pub family_off: u64,
    pub socktype_off: u64,
    pub protocol_off: u64,
    pub addrlen_off: u64,
    pub addr_off: u64,
    pub canonname_off: u64,
    pub next_off: u64,
}
rt::shown_piece!(AddrInfoLayout);
impl std::fmt::Display for AddrInfoLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "AddrInfoLayout {{ size: {}, flags_off: {}, family_off: {}, socktype_off: {}, protocol_off: {}, addrlen_off: {}, addr_off: {}, canonname_off: {}, next_off: {} }}",
            self.size,
            self.flags_off,
            self.family_off,
            self.socktype_off,
            self.protocol_off,
            self.addrlen_off,
            self.addr_off,
            self.canonname_off,
            self.next_off
        )
    }
}

// std/sys/dns.blood
/// C `struct addrinfo` / Win64 `ADDRINFOA` (48 bytes, 8-aligned on LP64 Linux x86-64/aarch64,
/// Darwin arm64/x86-64, and Win64 x86-64/arm64).
///
/// The two 8-byte pointers at offsets 24 and 32 depend on the C library:
/// - Linux (glibc or musl): `ptr_24` is `ai_addr`, `ptr_32` is `ai_canonname`.
/// - Android (Bionic) and Darwin: `ptr_24` is `ai_canonname`, `ptr_32` is `ai_addr`.
/// - Windows (`_WIN64` `ADDRINFOA`): `addrlen`+`pad` is 8-byte `size_t ai_addrlen` at 16,
///   `ptr_24` is `ai_canonname`, `ptr_32` is `ai_addr`.
/// `hints` leaves both zero.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct CAddrInfo {
    pub flags: i32,
    pub family: i32,
    pub socktype: i32,
    pub protocol: i32,
    pub addrlen: u32,
    pub pad: u32,
    pub ptr_24: u64,
    pub ptr_32: u64,
    pub next: u64,
}

// std/os.blood
/// A socket address as C sees it: `struct sockaddr_in` (16 bytes) at the front of a
/// `sockaddr_storage`-sized 128-byte place, so `connect` carries any family's address
/// (`getaddrinfo` writes up to 28 bytes for IPv6) without a second C shape. `port` and `addr` are
/// in network byte order. Darwin starts it with `len` (16) and a one-byte `family` (`AF_INET`, 2);
/// Linux with a two-byte little-endian `family`, so there `len` holds 2 and `family` 0
/// (`std.os.sockaddr_in`). Crosses into C by pointer.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct SockAddrIn {
    pub len: u8,
    pub family: u8,
    pub port: u16,
    pub addr: u32,
    pub zero: [u8; 120],
}

// std/sys/pal/win/fs.blood
/// Win32 `BY_HANDLE_FILE_INFORMATION` (52 bytes).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinByHandleFileInfo {
    pub attrs: u32,
    pub creation_lo: u32,
    pub creation_hi: u32,
    pub access_lo: u32,
    pub access_hi: u32,
    pub write_lo: u32,
    pub write_hi: u32,
    pub volume_serial: u32,
    pub size_hi: u32,
    pub size_lo: u32,
    pub nlink: u32,
    pub index_hi: u32,
    pub index_lo: u32,
}

// std/sys/pal/win/fs.blood
/// Win32 `WIN32_FILE_ATTRIBUTE_DATA` (36 bytes).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinFileAttrData {
    pub attrs: u32,
    pub creation_lo: u32,
    pub creation_hi: u32,
    pub access_lo: u32,
    pub access_hi: u32,
    pub write_lo: u32,
    pub write_hi: u32,
    pub size_hi: u32,
    pub size_lo: u32,
}

// std/sys/pal/win/fs.blood
/// Win32 `FILE_ATTRIBUTE_TAG_INFO` (8 bytes, align 4).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinFileAttrTagInfo {
    pub attrs: u32,
    pub reparse_tag: u32,
}

// std/sys/pal/win/fs.blood
/// Win32 `FILE_BASIC_INFO` (40 bytes, align 8).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinFileBasicInfo {
    pub creation_time: i64,
    pub last_access_time: i64,
    pub last_write_time: i64,
    pub change_time: i64,
    pub file_attributes: u32,
    pub _pad: u32,
}

// std/sys/pal/win/fs.blood
/// Win32 `FILE_STANDARD_INFO` (24 bytes, align 8).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinFileStandardInfo {
    pub alloc_size: i64,
    pub eof_size: i64,
    pub num_links: u32,
    pub delete_pending: u8,
    pub dir: u8,
    pub _pad: u16,
}

// std/rt/win32.blood
/// Win32 `FILETIME` (8 bytes, 4-byte aligned): 100-nanosecond intervals since 1601-01-01 UTC.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinFileTime {
    pub lo: u32,
    pub hi: u32,
}

// std/sys/pal/win/fs.blood
/// Win32 `WIN32_FIND_DATAW` (592 bytes, align 4; `FILETIME` split into `{u32, u32}` so
/// `reserved0` sits at exact offset `36` and `file_name` at offset `44`).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinFindDataW {
    pub attrs: u32,
    pub creation_lo: u32,
    pub creation_hi: u32,
    pub access_lo: u32,
    pub access_hi: u32,
    pub write_lo: u32,
    pub write_hi: u32,
    pub size_hi: u32,
    pub size_lo: u32,
    pub reserved0: u32,
    pub reserved1: u32,
    pub file_name: [u16; 260],
    pub alt_file_name: [u16; 14],
}

// std/sys/pal/win/fs.blood
/// Win64 `OVERLAPPED` (32 bytes, zero `Ptr<T>` fields).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinOverlapped {
    pub internal: u64,
    pub internal_high: u64,
    pub offset_low: u32,
    pub offset_high: u32,
    pub h_event: u64,
}

// std/sys/pal/win/kernel.blood
/// Win64 `PROCESS_INFORMATION` (24 bytes): all scalar/`u64` fields (`Ptr<T>` is forbidden in
/// `mut @repr(C)` out-structs).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinProcessInformation {
    pub h_process: u64,
    pub h_thread: u64,
    pub process_id: u32,
    pub thread_id: u32,
}

// std/rt/win32.blood
/// Win64 `SYSTEM_INFO` (48 bytes, 8-byte aligned): filled by `GetSystemInfo` to query `page_size`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinSystemInfo {
    pub oem_id: u32,
    pub page_size: u32,
    pub min_app_addr: u64,
    pub max_app_addr: u64,
    pub active_proc_mask: u64,
    pub num_processors: u32,
    pub processor_type: u32,
    pub alloc_granularity: u32,
    pub processor_level: u16,
    pub processor_revision: u16,
}

// std/sys/pal/win/host.blood
/// Win32 `SYSTEMTIME` (16 bytes, 2-aligned): unpacked calendar date and wall clock.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WinSystemTime {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

// std/sys/pal/win/net.blood
/// Win64 (`_WIN64`) `WSADATA` (408 bytes, 8-byte aligned) for `WSAStartup(0x0202, ...)`.
/// Uses `u64` for `vendor_info` (`char *lpVendorInfo`) because `mut @repr(C)` out-structs forbid
/// `Ptr<T>` fields.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WsaData {
    pub version: u16,
    pub high_version: u16,
    pub max_sockets: u16,
    pub max_udp_dg: u16,
    pub vendor_info: u64,
    pub description: [u8; 257],
    pub system_status: [u8; 129],
}

// std/result_tests.blood
/// Lends a row, a cell, its bytes or its label and fails past the end, the shape of a
/// statement's borrowed `column` read.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct Shelf {
    pub rows: Vec<rt::result_tests::Payload>,
    pub cells: Vec<ShelfCell>,
    pub bytes: Vec<u8>,
    pub label: Str,
}

// std/result_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub enum ShelfCell {
    Int(i64),
    Text(Str),
}

// std/result_tests.blood
/// What a `Shelf` read past its end fails with.
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum ShelfFault {
    Usage,
    Corrupt,
}

// std/rt/buf_realloc_tests.blood
#[derive(Clone, Copy, Debug)]
#[repr(align(32))]
#[cfg(test)]
pub struct RRAligned32 {
    pub a: u64,
    pub b: u64,
    pub c: u64,
    pub d: u64,
}

// std/rt/buf_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ReserveId {
    pub index: u64,
}

// std/simd_tests.blood
/// Pairs a 64-lane mask and 64-byte vector to exercise aggregate carrier ABI layout.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct MaskCarrier64 {
    pub mask: M8x64,
    pub vec: U8x64,
}

// std/slice_array_eq_tests.blood
/// A Mach-O image as far as its `LC_UUID`: a derived `Eq` compares the array field item by item.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct Image {
    pub uuid: [u8; 16],
    pub name: Str,
}

// std/slice_tests.blood
// ── Test element types ───────────────────────────────────────────────────────────────────────────
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct Pair64 {
    pub key: u64,
    pub tag: u64,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct TaggedU16 {
    pub key: u16,
    pub tag: u16,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct TaggedU32 {
    pub key: u32,
    pub tag: u32,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct TaggedI32 {
    pub key: i32,
    pub tag: u32,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct TaggedI64 {
    pub key: i64,
    pub tag: u64,
}

// std/slice_tests.blood
/// Non-`Copy` heap-owning item comparing only `key` to verify stability and payload integrity.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct TaggedStr {
    pub key: u32,
    pub tag: u32,
    pub payload: Str,
}

// std/slice_tests.blood
/// 8-byte non-`Copy` affine item (`@interior_mut` suppresses `Copy` without advice warnings).
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct NonCopyU32 {
    pub key: u32,
    pub tag: u32,
}

// std/slice_tests.blood
/// Non-transitive orderings: cyclic `0 < 1 < 2 < 0` and wrap-around signed difference.
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct CyclicU32 {
    pub key: u32,
    pub tag: u32,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct WrapU32 {
    pub key: u32,
    pub tag: u32,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct Wide32 {
    pub key: u64,
    pub tag: u64,
    pub pad: [u64; 2],
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct Wide40 {
    pub key: u64,
    pub tag: u64,
    pub pad: [u64; 3],
}

// std/slice_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct Wide144 {
    pub key: u64,
    pub tag: u64,
    pub pad: [u64; 16],
}

// std/slice_tests.blood
/// Reversed `u64` wrapper (must not take the native `u64` radix path), linear token, custom 1-byte `Eq`, and 1-byte enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct RevU64 {
    pub raw: u64,
}

// std/slice_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct LinTok {
    pub id: u64,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ParityByte {
    pub v: u8,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg(test)]
pub enum OneByteTag {
    Alpha,
    Beta,
    Gamma,
}
#[cfg(test)]
impl rt::Hash for OneByteTag {
    fn hash(&self) -> u64 {
        match self {
            OneByteTag::Alpha => (0xcbf2_9ce4_8422_2325u64 ^ 0).wrapping_mul(0x0000_0100_0000_01b3),
            OneByteTag::Beta => (0xcbf2_9ce4_8422_2325u64 ^ 1).wrapping_mul(0x0000_0100_0000_01b3),
            OneByteTag::Gamma => (0xcbf2_9ce4_8422_2325u64 ^ 2).wrapping_mul(0x0000_0100_0000_01b3),
        }
    }
}

// std/slice_tests.blood
// ── Distribution and policy enums ────────────────────────────────────────────────────────────────
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum AllocMode {
    AtMostOne,
    ExactOne,
    ZeroAlloc,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum RandShape {
    Bits,
    Pick3,
    Pick4,
    Pick5,
    Pick64K,
    Word,
}
#[cfg(test)]
rt::shown_piece!(RandShape);
#[cfg(test)]
impl std::fmt::Display for RandShape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RandShape::Bits => f.write_str("RandShape.Bits"),
            RandShape::Pick3 => f.write_str("RandShape.Pick3"),
            RandShape::Pick4 => f.write_str("RandShape.Pick4"),
            RandShape::Pick5 => f.write_str("RandShape.Pick5"),
            RandShape::Pick64K => f.write_str("RandShape.Pick64K"),
            RandShape::Word => f.write_str("RandShape.Word"),
        }
    }
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum Wide64RandMode {
    Pick128,
    Pick4,
}
#[cfg(test)]
rt::shown_piece!(Wide64RandMode);
#[cfg(test)]
impl std::fmt::Display for Wide64RandMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Wide64RandMode::Pick128 => f.write_str("Wide64RandMode.Pick128"),
            Wide64RandMode::Pick4 => f.write_str("Wide64RandMode.Pick4"),
        }
    }
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum PairRandMode {
    Pick64,
    Pick5,
}
#[cfg(test)]
rt::shown_piece!(PairRandMode);
#[cfg(test)]
impl std::fmt::Display for PairRandMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PairRandMode::Pick64 => f.write_str("PairRandMode.Pick64"),
            PairRandMode::Pick5 => f.write_str("PairRandMode.Pick5"),
        }
    }
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum RunKind {
    Asc,
    Desc,
    Const,
}

// std/slice_tests.blood
// ── to_vec ───────────────────────────────────────────────────────────────────────────────────────
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecCopyPair {
    pub a: u32,
    pub b: u64,
}

// std/slice_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct ToVecOwningRow {
    pub tag: Str,
    pub bytes: Vec<u8>,
    pub seq: u64,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep0 {
    pub x: u64,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep1 {
    pub a: ToVecDeep0,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep2 {
    pub a: ToVecDeep1,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep3 {
    pub a: ToVecDeep2,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep4 {
    pub a: ToVecDeep3,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep5 {
    pub a: ToVecDeep4,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep6 {
    pub a: ToVecDeep5,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep7 {
    pub a: ToVecDeep6,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep8 {
    pub a: ToVecDeep7,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ToVecDeep9 {
    pub a: ToVecDeep8,
}

// std/sort_tests.blood
/// Intentionally derives none of `Copy`, `Clone`, or `Eq` to prove `sort_by_key` only needs `Ord`.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct OwnedOrdKey {
    pub rank: i64,
    pub note: Vec<u64>,
}

// std/sort_tests.blood
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(test)]
pub struct WrapU64 {
    pub v: u64,
}

// std/sync/atomic_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct AtomicLinProbe {
    pub tag: u64,
}

// std/sync/channel_tests.blood
// ---- a cancelled scope ends a blocked `recv` or `send` ----
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct ChStopped {}

// std/sync/flight_tests.blood
/// A key that tells whether it equals another only once its caller is cancelled. All such keys hash alike.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct FlightSlow {
    pub id: u64,
}

// std/sys_host_tests.blood
/// Mutable trace for `MockTty` driving `std.sys.Tty.prompt_no_echo` without a hardware TTY.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct MockTtyState {
    pub raw_calls: u64,
    pub restore_calls: u64,
    pub last_raw_fd: i32,
    pub last_restore_fd: i32,
    pub saved_mode: TtyMode,
    pub restored_mode: TtyMode,
    pub fail_raw: Option<i32>,
    pub fail_restore: Option<i32>,
}

// std/sys/signals/sigpipe.blood
/// Packed 0..=3 byte spillover shared by Windows interactive console reads (leftover bytes from a
/// single UTF-16 scalar) and writes (trailing incomplete UTF-8 prefix, or 1..=2 remaining orphaned
/// raw bytes after a partial flush failure).
/// `packed` stores `len` in bits `0..8` and up to 3 buffered bytes in bits `8..32` (unused lanes
/// are always `0` so consumed bytes never linger); `handle` records the owning console `HANDLE`
/// and is `0` when empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WinConsoleSpill {
    pub packed: u32,
    pub handle: u64,
}

// std/sys/env.blood
/// Declarative environment specification for spawning a child process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChildEnv {
    /// Inherit the active environment (subject to the process layer's default filter).
    Inherit,
    /// Inherit the active environment and apply `patch` on top.
    InheritWith(EnvPatch),
    /// Pass `env` verbatim, without inheriting or filtering anything.
    Exact(EnvMap),
}

// std/sys/fs_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct AtomicFaultCfg {
    pub exists_left: u64,
    pub open_new_calls: u64,
    pub close_calls: u64,
    pub remove_calls: u64,
    pub rename_calls: u64,
    pub sync_calls: u64,
    pub sync_dir_calls: u64,
    pub fail_write: bool,
    pub fail_sync: bool,
    pub fail_close: bool,
    pub fail_rename: bool,
    pub fail_sync_dir: bool,
    pub rename_before_close: bool,
    pub last_sync_stable: bool,
}

// std/sys/pal/win/fs/convert.blood
/// Result of one incremental step of `win_pack_dir_info_step` over a native
/// `FILE_ID_BOTH_DIR_INFO` batch buffer.
#[derive(Clone, Copy, Debug)]
pub struct WinDirPackStep {
    pub written: u64,
    pub next_off: u64,
    pub no_space: bool,
}

// std/sys/pal/win/fs/paths.blood
/// Outcome of validating a `FindFirstFileW` fallback entry in `win_stat_ptr`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinFindFallbackOutcome {
    Accept(u32),
    Fail(i32),
}

// std/sys/pal/win/fs/paths.blood
/// Classification of a wide path for the `FindFirstFileW` locked-file fallback in `win_stat_ptr`.
#[derive(Clone, Copy, Debug)]
pub enum WinFindPathCheck {
    /// Safe to pass `units[0..trimmed_len]` (NUL-terminated) to `FindFirstFileW`.
    Ok(u64),
    /// Contains a wildcard (`*` or `?` past the `\\?\` prefix); must never call `FindFirstFileW`.
    Wildcard,
    /// Volume/UNC root, empty path, or `.`/`..` leaf; skip `FindFirstFileW`.
    RootOrDot,
}

// std/sys/pal/win/fs/paths.blood
/// Whether a Win32 stat operation follows a trailing symlink/junction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinStatFollow {
    Follow,
    NoFollow,
}

// std/sys/fs_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct GrowingReadState {
    pub kind: FileKind,
    pub stat_len: u64,
    pub chunk_count: u64,
    pub fail_stat_fd: Option<IoKind>,
    pub fail_read: Option<IoKind>,
    pub last_open_how: Option<OpenHow>,
    pub open_calls: u64,
    pub stat_fd_calls: u64,
    pub read_some_calls: u64,
    pub close_calls: u64,
}

// std/sys/fs/lock.blood
/// Linear cooperative file-lock guard over the sibling sentinel file `<dir>/.<leaf>.lock`.
///
/// Release it with [[std.sys.Fs.Lock.release]] under the same [[std.sys.Fs]] provider chain that
/// acquired it, matching [[std.sys.Fs]] descriptors. Releasing unlocks and closes the descriptor
/// and never unlinks the sentinel, so concurrent waiters cannot split onto two inodes across an
/// atomic rename of the target path. Cooperating callers must reserve the sentinel name and must
/// not unlink or replace the sentinel while any holder or waiter may exist.
///
/// `path` is split and joined with [[std.path.host_flavor]], matching [[std.sys.AtomicFile]] and
/// [[std.sys.Fs.write_atomic]], without resolving symlinks or hardlinks on `path`. This guard
/// coordinates only with callers locking the same sentinel path, not callers locking `path`
/// directly. On POSIX hosts, callers targeting virtual layers that fold `\` to `/` (such as
/// [[std.sys.SimFs]] and [[std.sys.MemFs]]) must pass `/`-separated paths so `\` is not parsed as
/// part of the leaf.
///
/// Invalid input paths (empty, embedded NUL, trailing separator, root or bare volume prefix, a
/// `.` or `..` leaf, or a Windows leaf that is not a single component, such as one holding `:`)
/// fail with `IoKind.Invalid` naming the input `path` without opening anything.
/// Propagated errors from [[std.sys.Fs.open]], [[std.sys.Fs.stat_fd]], and [[std.sys.Fs.lock]] keep
/// any non-empty path the active [[std.sys.Fs]] layer attached, falling back to the computed
/// sentinel path. Synthesized errors for non-regular sentinels (`IoKind.IsDir` or `IoKind.Invalid`)
/// and timeouts (`IoKind.TimedOut`) always name the computed sentinel path.
///
/// The sentinel name adds 6 bytes (`.` prefix and `.lock` suffix) without truncating the leaf, so
/// a leaf near the filesystem's name-length limit fails in [[std.sys.Fs.open]]. Because
/// [[std.sys.OpenHow.ReadWriteCreateNoFollow]] omits `O_NONBLOCK` on POSIX, a special file at the
/// sentinel path whose `open` waits (or a POSIX host where `O_RDWR` on a FIFO blocks, since POSIX
/// leaves that combination unspecified) can block inside [[std.sys.Fs.open]] before
/// [[std.sys.Fs.stat_fd]] rejects it.
#[derive(Debug)]
pub struct Lock {
    pub fd: Fd,
}

// std/sys/fs/lock_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum StatFault {
    PassThrough,
    Kind(FileKind),
    Fail(IoKind),
}

// std/sys/pal/win/paths.blood
/// Why `utf16_to_utf8` failed: the surrogate code unit at `at` is not half of a valid pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Utf16Invalid {
    pub at: u64,
}

// std/path.blood
/// The Win32 long-path prefix a path needs: `\\?\` for a drive-absolute path, `\\?\UNC\` for a
/// UNC share, and none for anything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinLongPrefix {
    None,
    Drive,
    Unc,
}

// std/sys/pal/win/paths.blood
/// Why `win_encode_wide_path_into` rejected a path: empty input or an embedded NUL byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinPathError {
    Empty,
    EmbeddedNul(u64),
}
rt::shown_piece!(WinPathError);
impl std::fmt::Display for WinPathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WinPathError::Empty => f.write_str("WinPathError.Empty"),
            WinPathError::EmbeddedNul(v0) => write!(f, "WinPathError.EmbeddedNul {{ at: {} }}", v0),
        }
    }
}

// std/sys/poll_tests.blood
/// A one-byte C buffer: what the live test moves through the pipe.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[cfg(test)]
pub struct PollTestByte {
    pub byte: u8,
}

// std/sys/poll_tests.blood
/// The two descriptors `pipe(2)` fills: the read end first, the write end second.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[cfg(test)]
pub struct PollTestFdPair {
    pub read_fd: i32,
    pub write_fd: i32,
}

// std/sys/poll.blood
/// `Shareable` + `Portable` cross-thread wake handle for a [[std.sys.Poller]] (non-copy, non-discard via its sealed
/// [[std.rt.AtomicCell]], so `.clone()` is refused and every handle is explicitly `.release()`d; call `.share()` to
/// hand a second owned reference to another thread, or borrow across a scoped `fork`).
///
/// Multiple concurrent [[std.sys.Waker.wake]] calls before the next `Poll.wait` drains coalesce
/// into at most one kernel signal (`eventfd` write on Linux, `EVFILT_USER` `NOTE_TRIGGER` on
/// Darwin, atomic bit on [[std.sys.Poll.Test]]). After `Poll.close`, `wake`
/// is a lock-free no-op and never touches a reused descriptor.
#[derive(Debug)]
pub struct Waker {
    pub cell: AtomicCell,
}

// std/sys/poll_tests.blood
/// Which `Tasks` provider [[poll_cancel_round]] cancels through.
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum PollCancelVia {
    Native,
    Det,
}

// std/sys/process.blood
#[derive(Clone, Debug)]
pub struct PreparedRawBatch {
    pub window: Vec<Command>,
    pub indices: Vec<u64>,
    pub results: Vec<BytesOutput>,
}

// std/sys/win_process/spawn.blood
#[derive(Clone, Copy, Debug)]
pub enum WinConsoleMode {
    DetachedNoWindow,
    InheritConsole,
}

// std/sys/process_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct FifoCaseResult {
    pub out: Output,
    pub text: Str,
    pub reader_exit: Exit,
    pub watchdog_fired: bool,
    pub opens: u64,
    pub close_writes: u64,
}

// std/sys/process/capture.blood
/// A running child process with independent, full-duplex `stdin`, `stdout`, and `stderr` pipes
/// ([[std.sys.spawn_io]]).
///
/// Structurally linear via `guard` (`PipeChildGuard`) and `sigpipe` (which holds a scoped,
/// reference-counted `SIG_IGN` while a POSIX `stdin` pipe is open): every handle must be consumed
/// by [[std.sys.IoChild.close]], [[std.sys.IoChild.close_exit]], [[std.sys.IoChild.wait]],
/// [[std.sys.IoChild.abort]], [[std.sys.IoChild.abort_if_cancelled]], or [[std.sys.IoChild.detach]],
/// leaving zero leaked parent descriptors or lingering `SIGPIPE` overrides (and zero zombies
/// except when intentionally disowned via `detach` while the parent stays alive).
#[derive(Debug)]
pub struct IoChild {
    pub guard: PipeChildGuard,
    pub child: Child,
    pub stdin: PipeEnds,
    pub poller: Vec<Poller>,
    pub events: Vec<PollEvent>,
    pub scratch: Vec<u8>,
    pub program: Str,
    pub out_bytes: Vec<u8>,
    pub err_bytes: Vec<u8>,
    pub win: WinPipeChild,
    pub sigpipe: Option<SigpipeGuard>,
    pub exit_waiter: ProcExitWaitState,
}

// std/sys/process/capture.blood
/// Returned by [[std.sys.IoChild.detach]] when clearing `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` on a
/// Windows grouped handle fails, returning the untouched linear `child` alongside the `error` so
/// the caller can call `abort`, `wait`, or retry without leaking the handle.
#[derive(Debug)]
pub struct IoDetachError {
    pub child: IoChild,
    pub error: IoError,
}

// std/sys/process/io_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct IoTestSavedSigpipe {
    pub linux: LinuxSigaction,
    pub darwin: DarwinSigaction,
}

// std/sys/pal/win/host/console_read.blood
/// Outcome of decoding one length-delimited UTF-16 chunk from `ReadConsoleW`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinConsoleRead {
    /// Clean end of console input (`n == 0` or leading Ctrl+Z `0x1A` with no pending surrogate).
    Eof,
    /// Decoded `n` code units into `out`, appending `bytes` UTF-8 bytes; a trailing high
    /// surrogate at `n - 1` is held in `pending_hi` for the next chunk.
    Data(u64),
}

// std/sys/timer_heap.blood
/// One optional deadline per slot as an indexed 4-ary min-heap ordered by `(due, slot)`.
/// [[std.sys.TimerHeap.set]] arms, moves or cancels a slot's deadline; [[std.sys.TimerHeap.next]]
/// reads the earliest; [[std.sys.TimerHeap.pop_due]] takes the earliest once it is due.
///
/// Slots are the caller's dense indices (a connection's slab index, say): the position table
/// grows to the highest slot armed, so pick small numbers and reuse freed ones. A slot is
/// cancelled by setting `None`; cancelling a slot with no deadline, or one never armed, allocates
/// nothing and only clears an untaken [[std.sys.TimerHeap.take_fired]] mark. Free a slot for reuse
/// by setting `None` even when it has no deadline, so a firing reported for its old owner is dropped.
#[derive(Clone, Debug)]
pub struct TimerHeap {
    /// Armed entries in heap order: each one's `(due, slot)` no later than its four children's.
    pub heap: Vec<TimerEntry>,
    /// Where each slot sits in `heap`, or `TIMER_UNARMED` / `TIMER_FIRED`.
    pub pos: Vec<u32>,
}

// std/tape_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct MustNotShow {}

// std/tasks_det_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct DetErrA {
    pub code: u64,
}

// std/tasks_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct WordErr {
    pub text: Str,
}

// std/tasks.blood
/// Raised by `with_timeout(d) { ... }` when `d <= 0` (immediately, without running the body) or
/// when `d` elapses before the body finishes. `with_timeout` races the body against
/// `CancelToken.wait_timeout` through `Tasks.fork` (matching `race` and `race_ok`), so for `d > 0`
/// deadline cancellation requires a concurrent `Tasks` layer (`Tasks.Deterministic` under the BIR
/// VM's cooperative fibers, or `PoolTasks` natively). Under native
/// `Tasks.Deterministic` (where `Tasks.fork` runs inline) or when a pool falls back to inline
/// execution under exhaustion, a blocking or long-running body cannot be preempted by the timer
/// task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timeout {}
rt::shown_piece!(Timeout);
impl std::fmt::Display for Timeout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Timeout {}")
    }
}

// std/text/builder.blood
/// An owned, growable UTF-8 text buffer.
///
/// Invariant: `out[0..out.len()]` is always well-formed UTF-8. The `out` field is private so
/// callers cannot write arbitrary bytes that break the invariant.
#[derive(Clone, Debug)]
pub struct Builder {
    pub out: Bytes,
}

#[cfg(test)]
impl Default for Builder {
    #[inline]
    fn default() -> Builder {
        rt::Builder::new()
    }
}

#[cfg(test)]
impl PartialEq for Builder {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        rt::bytes::eq(&self.out, &other.out)
    }
}
#[cfg(test)]
impl Eq for Builder {}

#[cfg(test)]
rt::shown_piece!(Builder);
#[cfg(test)]
impl std::fmt::Display for Builder {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = Str::new();
        if !self.out.is_empty() {
            s.push_str(rt::raw_str_view(&self.out));
        }
        f.write_str(&s)
    }
}

// std/time.blood
/// A stopwatch over the program's monotonic clock: `Timer.start()` reads `std.sys.Clock`
/// once and `elapsed_ns` / `elapsed_ms` give the span since. A test wires a fake `Clock`
/// layer and the span is exact; the monotonic clock never jumps, so elapsed only grows.
#[derive(Clone, Copy, Debug)]
pub struct Timer {
    pub start_ns: u64,
}

// std/vec_hof_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct ScoredItem {
    pub score: u64,
    pub id: u64,
    pub label: Str,
}

// std/vec_hof_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct FoldSummary {
    pub count: u64,
    pub total_score: u64,
    pub total_bytes: u64,
}

// std/vec_tests.blood
/// 8-byte `Copy` key-only `Ord` item without `Eq` (direct-run sort path).
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct SmallOrd {
    pub key: u32,
    pub tag: u32,
}

// std/vec_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct LinOrd {
    pub id: u64,
}

// std/vec_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct Boom {}

// std/vec_tests.blood
/// Owning struct with `str` and `Vec<str>` fields and neither `Eq` nor `Ord`.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct TaggedRow {
    pub key: Str,
    pub tags: Vec<Str>,
    pub n: u64,
}

// std/vec_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct LinZst {}

// std/vec_tests.blood
#[derive(Debug)]
#[cfg(test)]
pub struct LinByte {
    pub val: u8,
}

// std/vec_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct CopyTrap {
    pub cap: u64,
    pub len: u64,
    pub at: u64,
    pub from: u64,
    pub count: u64,
}

// std/vec_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct SliceWrap {
    pub v: Vec<u8>,
}

// std/vec/try_push_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct Wrap {
    pub v: Vec<u64>,
}

// std/bytes_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct SpareEmptyStats {
    pub added: u64,
    pub capacity: u64,
    pub remaining: u64,
    pub written_len: u64,
    pub total_len: u64,
    pub written_slice_len: u64,
    pub history_len: u64,
}

// std/sys/thread.blood
/// Per-spawn configuration for [[Thread.spawn]].
///
/// `name` rejects interior NUL bytes with `IoKind.Invalid` and is applied best-effort on the
/// child thread, truncated on a UTF-8 boundary to the OS limit (15 bytes on Linux, 63 bytes on
/// macOS; full UTF-16 on Windows when `SetThreadDescription` is available).
///
/// `stack_bytes: .None` uses the runtime default of 8 MiB. `.Some(0)` and values that overflow
/// when rounded up to the platform page size (64 KiB on Windows) fail with `IoKind.Invalid`;
/// smaller non-zero values clamp up to the platform minimum and round up to the page size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub name: Option<Str>,
    pub stack_bytes: Option<u64>,
}
rt::shown_piece!(Options);
impl std::fmt::Display for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Options {{ name: {}, stack_bytes: {} }}",
            rt::Shown(&self.name),
            rt::Shown(&self.stack_bytes)
        )
    }
}

// std/io_tests.blood
/// What one `ChunkTape` answers from.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct ChunkState {
    pub data: Vec<u8>,
    pub pos: u64,
    pub chunk: u64,
    pub reads: u64,
}

// std/io.blood
/// Sans-I/O streaming line buffer shared by [[std.io.FdLineReader]] and [[std.io.StdinLineReader]].
/// `buf[start..len]` holds unread bytes; `scan` is the furthest byte already searched for `\n` so
/// multi-chunk lines are scanned once (never quadratically and never re-scanned on extraction).
/// Bytes after a returned line stay in `buf`, so successive buffered lines cost no extra read.
#[derive(Clone, Debug)]
pub struct LineBuf {
    pub buf: Bytes,
    pub start: u64,
    pub scan: u64,
    pub eof: bool,
    pub failed: bool,
    pub line: u64,
    pub opts: rt::io::Options,
}

// std/io.blood
/// What one non-blocking fill attempt learned.
#[derive(Clone, Copy, Debug)]
pub enum Fill {
    Read,
    NeedMore,
    Eof,
}

// std/io_tests.blood
/// Outcome of draining every ready line from a non-blocking reader.
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum SeededStop {
    NeedMore,
    Eof,
    TooLong,
}

// std/os_tests.blood
#[derive(Clone, Copy, Debug)]
#[repr(C)]
#[cfg(test)]
pub struct RawEnvBuf {
    pub bytes: [u8; 32],
}

// std/sys/dns.blood
/// `getaddrinfo` `EAI_*` error codes for a target OS (`0` Linux, `1` Darwin, `2` Windows).
#[derive(Clone, Copy, Debug)]
pub struct DnsEaiConsts {
    pub badflags: i32,
    pub noname: i32,
    pub again: i32,
    pub fail_code: i32,
    pub nodata: i32,
    pub family: i32,
    pub socktype: i32,
    pub service: i32,
    pub memory: i32,
    pub system: i32,
    pub overflow: i32,
}

// std/os/errno_gen.blood
/// One named `errno`: its code, the C name, and the text `strerror` gives for it here.
#[derive(Clone, Debug)]
pub struct ErrnoRow {
    pub code: i32,
    pub name: Str,
    pub text: Str,
}

// std/os/errno_gen.blood
/// One canonical `errno` entry across Linux (`0`), macOS (`1`), and Windows MSVC UCRT (`2`).
/// Every `std.os.E*` constant, `Errno.name`, `Errno.message`, and the cross-platform ABI probe
/// derive directly from this table.
#[derive(Clone, Debug)]
pub struct ErrnoSpec {
    pub name: Str,
    pub linux: i32,
    pub macos: i32,
    pub windows: i32,
    pub text: ErrnoText,
}

// std/perf.blood
/// Stack buffer for `/proc/self/statm` so `rss_bytes` allocates zero heap memory.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct StatmBuf {
    pub bytes: [u8; 128],
}

// std/sim/fs_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct SimCopySpyState {
    pub fs: SimFs,
    pub log: Vec<Str>,
    pub fail_resolve_at: u64,
    pub resolve_count: u64,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct ChunkProbe {
    pub order_ok: bool,
    pub len_ok: bool,
    pub seen: u64,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct SearchProbe {
    pub p1: u64,
    pub p2: u64,
    pub hit: Option<u64>,
    pub miss: Option<u64>,
}

// std/slice_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum DetShape {
    Asc,
    Desc,
    Const,
    OrganPipe,
    Sawtooth,
    DescQuads,
    ZipEnds,
    SwappedBlocks,
    Mod7,
}
#[cfg(test)]
rt::shown_piece!(DetShape);
#[cfg(test)]
impl std::fmt::Display for DetShape {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DetShape::Asc => f.write_str("DetShape.Asc"),
            DetShape::Desc => f.write_str("DetShape.Desc"),
            DetShape::Const => f.write_str("DetShape.Const"),
            DetShape::OrganPipe => f.write_str("DetShape.OrganPipe"),
            DetShape::Sawtooth => f.write_str("DetShape.Sawtooth"),
            DetShape::DescQuads => f.write_str("DetShape.DescQuads"),
            DetShape::ZipEnds => f.write_str("DetShape.ZipEnds"),
            DetShape::SwappedBlocks => f.write_str("DetShape.SwappedBlocks"),
            DetShape::Mod7 => f.write_str("DetShape.Mod7"),
        }
    }
}

// std/sys_host_tests.blood
/// Fake `Fs` backed by a tiny table of `(path, kind, mode, target)` entries for pure, OS-agnostic
/// `std.sys.which_for` tests covering POSIX execute bits, symlinks, Windows CWD refusal, and `.bat`/`.cmd`.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct WhichEntry {
    pub path: Str,
    pub kind: FileKind,
    pub mode: u16,
    pub target: Str,
}

// std/sys_host_tests.blood
/// `Stdio` layer that delivers one byte per `read_in` call from a fed buffer (with optional I/O
/// failure after `fail_after` bytes) to test chunk-boundary and read-error paths.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct StepStdioState {
    pub data: Bytes,
    pub pos: u64,
    pub fail_code: Option<i32>,
    pub fail_at: u64,
}

// std/sys_host_tests.blood
/// `Stdio` layer that feeds `data`, allows the first `write_err_bytes` call (the prompt), and fails
/// the second `write_err_bytes` call (the trailing newline) with `EPIPE`.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct NewlineFailStdioState {
    pub data: Bytes,
    pub sent: bool,
    pub err_writes: u64,
}

// std/sys_host_tests.blood
/// Test `Stdio` layer backed by a live Linux PTY slave fd: injects `payload` into `master` when the
/// prompt is written (after `raw_mode`'s `TCSETSF` has completed) and reads unechoed bytes from `slave`.
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct TtyTestTtyTestPtyStdioState {
    pub master: i32,
    pub slave: i32,
    pub injected: bool,
    pub payload: Bytes,
    pub stderr_buf: Bytes,
}

// std/sys_host_tests.blood
/// `Stdio` layer that writes stderr directly to a raw descriptor to test POSIX `SIGPIPE` blocking.
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub struct RawErrFdState {
    pub fd: i32,
}

// std/sys_host_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct WriteOutLayerResults {
    pub capture_out: Str,
    pub capture_err: Str,
    pub null_ok: bool,
    pub nested_out: Str,
    pub forwarded_out: Str,
    pub broken_pipe_ok: bool,
    pub full_ok: bool,
}

// std/sys_host_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct RecordingStdioState {
    pub data: Vec<u8>,
    pub pos: u64,
    pub chunk_cap: u64,
    pub pulled: u64,
    pub peak_cap: u64,
    pub max_ask: u64,
}

// std/sys_host_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct SimWinConsoleState {
    pub units: Vec<u16>,
    pub pos: u64,
    pub handle: u64,
    pub spill: WinConsoleSpill,
    pub reads: u64,
}

// std/sys/pal/win/fs/convert.blood
#[derive(Clone, Copy, Debug)]
pub enum Utf16Pack {
    Written(u64),
    NoSpace,
    Malformed,
}

// std/sys/fs/lock_tests.blood
#[derive(Clone, Copy, Debug)]
#[cfg(test)]
pub enum LockFault {
    PassThrough,
    ContendTimes(u64),
    Fail(IoKind),
}

// std/sys/fs/lock_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct Record {
    pub open_calls: u64,
    pub stat_calls: u64,
    pub lock_calls: u64,
    pub unlock_calls: u64,
    pub close_calls: u64,
    pub last_path: Str,
    pub error_path: Str,
    pub last_how: Option<OpenHow>,
    pub last_mode: Option<FlockMode>,
    pub last_opened_fd: Option<i32>,
    pub last_closed_fd: Option<i32>,
    pub open_error: Option<IoKind>,
    pub unlock_error: Option<IoKind>,
    pub stat_fault: StatFault,
    pub lock_fault: LockFault,
}

// std/sys/fs/os_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct DirRequest {
    pub path: Str,
    pub mode: u32,
}

// std/sys/poll.blood
/// The address of a heap-pinned, refcounted atomic cell, held as one reference to it. The
/// compiler's crossing rules make `std.rt.AtomicCell` always `Portable + Shareable` (every thread
/// only touches the cell's bytes through atomics), and `linear` keeps a holder from dropping its
/// reference silently: it must be spent with an explicit release.
#[derive(Debug)]
pub struct AtomicCell {
    pub addr: u64,
}

// std/sys/process/capture/drain.blood
/// Which captured child stream a streaming read on [[std.sys.PipeChild]] targets.
#[derive(Clone, Copy, Debug)]
pub enum PipeStream {
    Stdout,
    Stderr,
}

// std/sys/pal/watch.blood
/// Opened Linux watcher descriptors (`inotify` fd and `epoll` fd).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinuxWatchHandles {
    pub ifd: i32,
    pub ep: i32,
}
rt::shown_piece!(LinuxWatchHandles);
impl std::fmt::Display for LinuxWatchHandles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "LinuxWatchHandles {{ ifd: {}, ep: {} }}",
            self.ifd, self.ep
        )
    }
}

// std/sys/timer_heap.blood
/// One armed deadline and its slot, stored inline in `TimerHeap.heap` so sifting compares
/// contiguous words with no indirect load.
#[derive(Clone, Copy, Debug)]
pub struct TimerEntry {
    pub due: u64,
    pub slot: u32,
}

// std/test/host_helpers_tests.blood
#[derive(Clone, Debug)]
#[cfg(test)]
pub struct ProcTapeState {
    pub last_program: Str,
    pub last_args: Vec<Str>,
    pub last_raw_win: Option<Str>,
    pub next_code: u8,
    pub next_stderr: Str,
    pub calls: u64,
}

// std/os/net.blood
/// Target-varying socket constants (`<sys/socket.h>`, `<winsock2.h>`, `<sys/ioctl.h>`) stated
/// once per OS (`0` Linux, `1` macOS, `2` Windows) so both runtime constants and cross-OS ABI
/// probes derive from one source of truth.
#[derive(Clone, Copy, Debug)]
pub struct NetConsts {
    pub af_inet6: i32,
    pub sol_socket: i32,
    pub so_reuseaddr: i32,
    pub so_broadcast: i32,
    pub so_error: i32,
    pub so_sndbuf: i32,
    pub so_rcvbuf: i32,
    pub fionread: u64,
}

// std/perf.blood
/// Darwin `struct rusage_info_v4` (`296` bytes).
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct CRusageInfoV4 {
    pub words: [u64; 37],
}

// std/os/net.blood
/// Two `struct iovec` entries in one `@repr(C)` record (`{ base, len, base, len }` on 64-bit
/// Linux and Darwin): what `std.os.send_vectored2` hands `sendmsg(2)` or `writev(2)`.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct NetIov2 {
    pub a_base: u64,
    pub a_len: u64,
    pub b_base: u64,
    pub b_len: u64,
}

// std/os/net.blood
/// 64-bit Linux `struct msghdr` layout with a null name/control: `msg_iov` points at the stack
/// [[NetIov2]] and `msg_iovlen` holds its active entry count.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct NetMsgHdr2 {
    pub name: u64,
    pub namelen: u32,
    pub pad0: u32,
    pub iov: u64,
    pub iovlen: u64,
    pub control: u64,
    pub controllen: u64,
    pub flags: i32,
    pub pad1: i32,
}

// std/os/unix.blood
/// One Unix-domain address as the kernel reads it: `sockaddr_un` bytes in a Linux-sized
/// 110-byte buffer. Darwin fills its 106-byte `sun_len` + `sun_family` + `sun_path[104]` prefix
/// and passes that shorter length; Linux fills `sun_family` at 0 and `sun_path` at 2. Passed by
/// pointer to `bind`/`connect` with the exact address length.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct UnixAddress {
    pub bytes: [u8; 110],
}

// std/sys/process/capture/pipe_io.blood
/// Wait policy for [[pipe_read_posix_loop]].
#[derive(Clone, Copy, Debug)]
pub enum PipeReadMode {
    /// `PipeChild`: wait without cancel-scope slicing or the single-fd deadline shortcut, and
    /// check `deadline` after `poll(2)` only when a sibling stream was drained while the target
    /// remained unreadable (so a bare poll wake gets one final non-blocking read attempt).
    Plain,
    /// `IoChild`: slice waits to `IO_CANCEL_SLICE_NS` under a live cancel scope, fail `EINTR` on
    /// cancellation, take the [[io_read_single_fd_within]] shortcut when no sibling pipe is open
    /// and a deadline is set, and fail `TimedOut` after `poll(2)` whenever the target is not ready
    /// and `deadline` has passed.
    Cancellable,
}
