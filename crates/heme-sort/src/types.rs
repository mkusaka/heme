//! `apps/bsort/types.blood`.
use crate::*;

/// Sort ordering mode (mutually exclusive per key or globally).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SortMode {
Byte,
Numeric,
GeneralNumeric,
HumanNumeric,
Version,
Month,
Random,
}

/// Ordering flags for global defaults or an individual `-k` key.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KeyFlags {
pub(crate) mode: SortMode,
pub(crate) reverse: bool,
pub(crate) ignore_case: bool,
pub(crate) ignore_blanks_start: bool,
pub(crate) ignore_blanks_end: bool,
pub(crate) dictionary: bool,
pub(crate) ignore_nonprinting: bool,
pub(crate) has_local_opts: bool,
}

/// Parsed `-k F[.C][OPTS][,F[.C][OPTS]]` specification.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KeySpec {
/// 1-based start field (>= 1).
pub(crate) start_field: u64,
/// 1-based char offset within start field (0 means omitted -> 1).
pub(crate) start_char: u64,
/// 1-based end field (0 means to end of line).
pub(crate) end_field: u64,
/// 1-based char offset within end field (0 means end of end_field).
pub(crate) end_char: u64,
/// Effective flags (resolved from local or global options).
pub(crate) flags: KeyFlags,
}

/// Check mode (`-c` / `-C`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CheckMode {
None,
Diagnose,
Quiet,
}

/// What `bsort` runs after parsing `argv`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CliAction {
Run,
Help,
Version,
}

/// Full parsed CLI options for `bsort`.
#[derive(Debug)]
pub(crate) struct Options {
pub(crate) prog_name: Str,
pub(crate) global: KeyFlags,
pub(crate) keys: Vec<KeySpec>,
pub(crate) sep: Option<u8>,
pub(crate) unique: bool,
pub(crate) stable: bool,
pub(crate) check: CheckMode,
pub(crate) merge: bool,
pub(crate) zero_terminated: bool,
pub(crate) output_path: Option<OsPath>,
/// Memory budget in bytes (`-S`); 0 means default (in-memory unless huge).
pub(crate) buffer_size: u64,
pub(crate) temp_dirs: Vec<OsPath>,
/// Parallelism (`--parallel`); 0 means auto (`Tasks.width()`).
pub(crate) parallel: u64,
/// Max merge inputs per pass (`--batch-size`, default 16 capped by the descriptor limit, min 2).
pub(crate) batch_size: u64,
/// Per-run random seed for `-R`.
pub(crate) random_seed: u64,
pub(crate) files: Vec<OsPath>,
pub(crate) action: CliAction,
}

/// Byte span `[lo, hi)` inside a buffer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
pub(crate) lo: u64,
pub(crate) hi: u64,
}

/// A 16-byte index entry. The byte offset is also the original sequence number.
/// The run builder bounds each indexed window to 32 bits. Oversize records
/// pass straight through as singleton runs, with 64-bit I/O positions.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LineRec {
pub(crate) key: u64,
pub(crate) off: u32,
pub(crate) len: u32,
}

/// Errors produced during option parsing, I/O, sorting, or watched signal interruption.
#[derive(Clone, Debug)]
pub(crate) enum SortFault {
Usage(Str),
OptionError(Str),
Choice { msg: Str, valid: Str },
Io(Str),
Interrupted(Signal),
BrokenPipe,
}

/// Returns the line delimiter byte (`'\0'` if `-z`, else `'\n'`).
#[inline]
pub(crate) fn types_delim(opts: &Options) -> u8 {
if opts.zero_terminated {
0
} else {
b'\n'
}
}

/// Returns whether a key has any text-filtering modifier (`-d`, `-i`, `-f`).
#[inline]
pub(crate) fn types_has_text_mods(f: KeyFlags) -> bool {
f.ignore_case || f.dictionary || f.ignore_nonprinting
}

/// Returns whether a key uses plain bytewise ordering with no modifiers.
#[inline]
pub(crate) fn types_is_plain_byte(f: KeyFlags) -> bool {
matches!(f.mode, SortMode::Byte) && !f.ignore_case && !f.dictionary && !f.ignore_nonprinting && !f.ignore_blanks_start
}
