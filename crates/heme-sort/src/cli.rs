//! `apps/bsort/cli.blood`.
use crate::*;

/// Keep process effects at entry: host memory for `-S N%` and the open-file
/// limit for `--batch-size`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CliContext {
pub(crate) physical: u64,
pub(crate) max_batch: u64,
}

/// Fallback for hosts without a Linux memory report.
pub(crate) const CLI_PHYS_BYTES: u64 = 17_179_869_184;

/// Default merge fan-in when descriptor headroom allows (GNU `sort` uses 16).
pub(crate) const CLI_DEFAULT_BATCH: u64 = 16;

/// Minimum merge fan-in required to make progress across merge passes.
pub(crate) const CLI_MIN_BATCH: u64 = 2;

/// Descriptors kept free alongside open merge inputs: stdin/stdout/stderr (3),
/// the signal watcher (1), the output or staged-output file (or active streaming
/// input during compaction) (1), and one intermediate merge temporary file (1).
pub(crate) const CLI_MERGE_RESERVED_FDS: u64 = 6;

/// Maximum simultaneous merge inputs permitted by soft descriptor limit `fd_limit`,
/// after reserving stdio, signal watching, output/staging, and temporary files.
pub(crate) fn cli_max_batch(fd_limit: u64) -> u64 {
if fd_limit > CLI_MERGE_RESERVED_FDS {
fd_limit - CLI_MERGE_RESERVED_FDS
} else {
0
}
}

/// Ordering-option bits used only to reproduce GNU's incompatible-combination diagnostics.
pub(crate) const CLI_BIT_D: u16 = 1;

pub(crate) const CLI_BIT_F: u16 = 2;

pub(crate) const CLI_BIT_G: u16 = 4;

pub(crate) const CLI_BIT_H: u16 = 8;

pub(crate) const CLI_BIT_I: u16 = 16;

pub(crate) const CLI_BIT_M: u16 = 32;

pub(crate) const CLI_BIT_N: u16 = 64;

pub(crate) const CLI_BIT_R: u16 = 128;

pub(crate) const CLI_BIT_V: u16 = 256;

/// The one program name: the usage line, `--version`, temp-file seeds and every
/// diagnostic read it.
pub(crate) const CLI_PROG: &str = "hsort";

/// The one release fact: `--version` reads it.
pub(crate) const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

/// The `--version` line, derived from [[VERSION_TRIPLE]].
pub(crate) const BSORT_VERSION: &str = concat!("hsort ", env!("CARGO_PKG_VERSION"));

/// GNU `--help` body; it ends with a newline.
pub(crate) const CLI_HELP_TEXT: &str = "hsort - sort lines of text files\n\nUsage: hsort [OPTION]... [FILE]...\nWrite sorted concatenation of all FILE(s) to standard output.\n\nWith no FILE, or when FILE is -, read standard input.\n\nOrdering options:\n  -b, --ignore-leading-blanks  ignore leading blanks\n  -d, --dictionary-order       consider only blanks and alphanumeric characters\n  -f, --ignore-case            fold lower case to upper case characters\n  -g, --general-numeric-sort   compare according to general numerical value\n  -h, --human-numeric-sort     compare human readable numbers (e.g., 2K 1G)\n  -i, --ignore-nonprinting     consider only printable characters\n  -M, --month-sort             compare (unknown) < 'JAN' < ... < 'DEC'\n  -n, --numeric-sort           compare according to string numerical value\n  -R, --random-sort            shuffle, but group identical keys together\n      --sort=WORD              sort by WORD: general-numeric, human-numeric,\n                                 month, numeric, random, version\n  -r, --reverse                reverse the result of comparisons\n  -V, --version-sort           natural sort of (version) numbers within text\n\nOther options:\n  -c, --check                  check for sorted input; do not sort\n  -C, --check=quiet            like -c, but do not report the first bad line\n      --check=diagnose-first   like -c, but report the first bad line (default)\n      --check=silent           alias for --check=quiet\n  -k, --key=KEYDEF             sort via a key; KEYDEF gives location and type\n  -m, --merge                  merge already sorted files; do not sort\n  -o, --output=FILE            write result to FILE instead of standard output\n  -s, --stable                 stabilize sort by disabling last-resort comparison\n  -S, --buffer-size=SIZE       use SIZE for main memory buffer\n  -t, --field-separator=SEP    use SEP instead of non-blank to blank transition\n  -T, --temporary-directory=DIR\n                               use DIR for temporaries, not TMPDIR or /tmp\n  -u, --unique                 output only the first of an equal run\n  -z, --zero-terminated        line delimiter is NUL, not newline\n      --parallel=N             set the number of sorts run concurrently to N\n      --batch-size=N           merge at most N inputs at once\n      --help                   display this help and exit\n      --version                output version information and exit\n\nKEYDEF is F[.C][OPTS][,F[.C][OPTS]] for start and stop position, where F is\na field number and C a character position in the field; both are origin 1,\nand the stop position defaults to the line's end.  OPTS is one or more\nsingle-letter ordering options [bdfghiMnrRV], which override global ordering\noptions for that key.  If no key is given, use the entire line as the key.\n\nSIZE may be followed by the following multiplicative suffixes: % 1% of\nmemory, b 1, K 1024 (default), and so on for M, G, T, P, E, Z, Y, R, Q.\n";

/// One CLI option, shared by its short, bundled, and long spellings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CliOpt {
IgnoreLeadingBlanks,
DictionaryOrder,
IgnoreCase,
GeneralNumeric,
HumanNumeric,
IgnoreNonprinting,
MonthSort,
NumericSort,
RandomSort,
Reverse,
VersionSort,
Sort,
Check,
CheckQuiet,
Key,
Merge,
Output,
Stable,
BufferSize,
FieldSeparator,
TemporaryDirectory,
Unique,
ZeroTerminated,
Parallel,
BatchSize,
Help,
Version,
Reserved,
}

/// One CLI option. This is the single place a flag's spellings, value grammar and
/// ordering fact live: the long/short lookup, [[cli_opt_takes_value]], the ordering
/// bits and the `-k` modifier grammar all read this entry instead of restating it.
/// Keep GNU's option order for ambiguity diagnostics, including the names reserved
/// by facilities we don't implement. Only -C has no long spelling of its own.
#[derive(Debug)]
pub(crate) struct CliOption {
pub(crate) name: &'static str,
pub(crate) opt: CliOpt,
pub(crate) short: u8,
/// `--long=VALUE` and `-oVALUE` consume the rest of the word or the next one.
pub(crate) takes_value: bool,
/// The ordering bit a valueless filter contributes to GNU's incompatible set
/// (`-d`, `-f`, `-i`); a mode option contributes through [[cli_mode_bit]].
pub(crate) bit: u16,
/// The global sort mode this option selects (`--sort=WORD` reads its word instead).
pub(crate) mode: Option<SortMode>,
}

pub(crate) const CLI_OPTIONS: [CliOption; 30] = [CliOption { name: "ignore-leading-blanks", opt: CliOpt::IgnoreLeadingBlanks, short: b'b', takes_value: false, bit: 0, mode: None }, CliOption { name: "check", opt: CliOpt::Check, short: b'c', takes_value: false, bit: 0, mode: None }, CliOption { name: "compress-program", opt: CliOpt::Reserved, short: 0, takes_value: false, bit: 0, mode: None }, CliOption { name: "debug", opt: CliOpt::Reserved, short: 0, takes_value: false, bit: 0, mode: None }, CliOption { name: "dictionary-order", opt: CliOpt::DictionaryOrder, short: b'd', bit: CLI_BIT_D, takes_value: false, mode: None }, CliOption { name: "ignore-case", opt: CliOpt::IgnoreCase, short: b'f', bit: CLI_BIT_F, takes_value: false, mode: None }, CliOption { name: "files0-from", opt: CliOpt::Reserved, short: 0, takes_value: false, bit: 0, mode: None }, CliOption { name: "general-numeric-sort", opt: CliOpt::GeneralNumeric, short: b'g', mode: Some(SortMode::GeneralNumeric), takes_value: false, bit: 0 }, CliOption { name: "ignore-nonprinting", opt: CliOpt::IgnoreNonprinting, short: b'i', bit: CLI_BIT_I, takes_value: false, mode: None }, CliOption { name: "key", opt: CliOpt::Key, short: b'k', takes_value: true, bit: 0, mode: None }, CliOption { name: "merge", opt: CliOpt::Merge, short: b'm', takes_value: false, bit: 0, mode: None }, CliOption { name: "month-sort", opt: CliOpt::MonthSort, short: b'M', mode: Some(SortMode::Month), takes_value: false, bit: 0 }, CliOption { name: "numeric-sort", opt: CliOpt::NumericSort, short: b'n', mode: Some(SortMode::Numeric), takes_value: false, bit: 0 }, CliOption { name: "human-numeric-sort", opt: CliOpt::HumanNumeric, short: b'h', mode: Some(SortMode::HumanNumeric), takes_value: false, bit: 0 }, CliOption { name: "version-sort", opt: CliOpt::VersionSort, short: b'V', mode: Some(SortMode::Version), takes_value: false, bit: 0 }, CliOption { name: "random-sort", opt: CliOpt::RandomSort, short: b'R', mode: Some(SortMode::Random), takes_value: false, bit: 0 }, CliOption { name: "random-source", opt: CliOpt::Reserved, short: 0, takes_value: false, bit: 0, mode: None }, CliOption { name: "sort", opt: CliOpt::Sort, takes_value: true, short: 0, bit: 0, mode: None }, CliOption { name: "output", opt: CliOpt::Output, short: b'o', takes_value: true, bit: 0, mode: None }, CliOption { name: "reverse", opt: CliOpt::Reverse, short: b'r', takes_value: false, bit: 0, mode: None }, CliOption { name: "stable", opt: CliOpt::Stable, short: b's', takes_value: false, bit: 0, mode: None }, CliOption { name: "batch-size", opt: CliOpt::BatchSize, takes_value: true, short: 0, bit: 0, mode: None }, CliOption { name: "buffer-size", opt: CliOpt::BufferSize, short: b'S', takes_value: true, bit: 0, mode: None }, CliOption { name: "field-separator", opt: CliOpt::FieldSeparator, short: b't', takes_value: true, bit: 0, mode: None }, CliOption { name: "temporary-directory", opt: CliOpt::TemporaryDirectory, short: b'T', takes_value: true, bit: 0, mode: None }, CliOption { name: "unique", opt: CliOpt::Unique, short: b'u', takes_value: false, bit: 0, mode: None }, CliOption { name: "zero-terminated", opt: CliOpt::ZeroTerminated, short: b'z', takes_value: false, bit: 0, mode: None }, CliOption { name: "parallel", opt: CliOpt::Parallel, takes_value: true, short: 0, bit: 0, mode: None }, CliOption { name: "help", opt: CliOpt::Help, short: 0, takes_value: false, bit: 0, mode: None }, CliOption { name: "version", opt: CliOpt::Version, short: 0, takes_value: false, bit: 0, mode: None }];

/// The `-k` ordering letters, in GNU's order. Each one's bit, mode and field effect
/// comes from its [[CLI_OPTIONS]] entry, so the key grammar never restates a flag.
pub(crate) const CLI_KEY_MODS: [u8; 11] = [b'b', b'd', b'f', b'g', b'h', b'i', b'M', b'n', b'r', b'R', b'V'];

/// GNU-compatible `--help` body, newline-terminated.
pub(crate) fn cli_help_text() -> Str {
rt::text(&[&CLI_HELP_TEXT])
}

/// `--version` line, newline-terminated.
pub(crate) fn cli_version_text() -> Str {
rt::text(&[&BSORT_VERSION, &"\n"])
}

pub(crate) fn cli_bad_utf8_fault(arg_no: u64, base_off: u64, slice: &[u8], at: u64) -> SortFault {
let bad: u8 = if at < slice.len() as u64 {
slice[at as usize]
} else {
0
};
let err: heme_cli::Utf8Error = heme_cli::Utf8Error { index: arg_no, at: base_off + at, byte: bad };
SortFault::OptionError(err.message())
}

pub(crate) fn cli_check_utf8(arg_no: u64, base_off: u64, slice: &[u8]) -> Result<(), SortFault> {
match rt::bytes::validate_utf8(slice) { Ok(()) => {}, Err(Malformed { at }) => return Err(cli_bad_utf8_fault(arg_no, base_off, slice, at)), };
Ok(())
}

pub(crate) fn cli_require_utf8(arg_no: u64, base_off: u64, slice: &[u8]) -> Result<Str, SortFault> {
Ok(match bytes_to_str(slice) { Ok(v) => v, Err(Malformed { at }) => return Err(cli_bad_utf8_fault(arg_no, base_off, slice, at)), })
}

pub(crate) fn cli_fail_missing_arg(flag: &str) -> Result<(), SortFault> {
if flag.starts_with("--") {
return Err(SortFault::OptionError(rt::text(&[&"option '", &flag, &"' requires an argument"])));
}
Err(SortFault::OptionError(rt::text(&[&"option requires an argument -- '", &flag, &"'"])))
}

/// Validates an option value after `--help` or `--version` when strict UTF-8 is not
/// active: raw OS-byte paths and single-byte (or `\0`) separators stay opaque.
pub(crate) fn cli_validate_raw_value(opt: CliOpt, vb: &[u8], arg_no: u64, offset: u64) -> Result<(), SortFault> {
let allow_raw: bool = match opt {
CliOpt::Output | CliOpt::TemporaryDirectory => true,
CliOpt::FieldSeparator => vb.len() <= 1 || rt::bytes::eq(vb, b"\\0"),
_ => false,
};
if !allow_raw {
cli_check_utf8(arg_no, offset, vb)?;
};
Ok(())
}

/// Applies an option's raw value in normal mode, or only checks its UTF-8 contract
/// once `--help` or `--version` has switched the scanner into `tail` mode.
/// Checks `strict_utf8` up front because separate-word values skip the top-of-loop scan.
pub(crate) fn cli_consume_raw_value(o: &mut Options, bits: &mut u16, has_batch: &mut bool, opt: CliOpt, vb: &[u8], arg_no: u64, offset: u64, limits: CliContext, tail: bool, strict_utf8: bool) -> Result<(), SortFault> {
if strict_utf8 {
cli_check_utf8(arg_no, offset, vb)?;
}
if tail {
cli_validate_raw_value(opt, vb, arg_no, offset)
} else {
cli_apply_raw_value(o, bits, opt, vb, arg_no, offset, limits)?;
if matches!(opt, CliOpt::BatchSize) {
*has_batch = true;
};
Ok(())
}
}

/// Parses raw OS-byte `argv[1..]` operands in one pass for `os`; `seed` seeds `-R`.
/// Once `--help` or `--version` appears, the same scanner stays in the loop to
/// enforce the UTF-8 argument contract on the remaining tail without applying
/// further options or semantic errors (turning strict after any unknown option).
pub(crate) fn cli_parse_raw_args_for(os: Os, prog: &str, raw: &[Bytes], seed: u64, limits: CliContext) -> Result<Options, SortFault> {
let mut o = Options { prog_name: rt::owned(&prog), global: KeyFlags { mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false }, keys: Vec::new(), sep: None, unique: false, stable: false, check: CheckMode::None, merge: false, zero_terminated: false, output_path: None, buffer_size: 0, temp_dirs: Vec::new(), parallel: 0, batch_size: CLI_DEFAULT_BATCH, random_seed: seed, files: Vec::new(), action: CliAction::Run };
let mut bits: u16 = 0;
let mut has_batch: bool = false;
let mut literal: bool = false;
let mut saw_unknown: bool = false;
let mut pos: u64 = 0;
while pos < raw.len() as u64 {
let rb = &raw[pos as usize];
let arg_no: u64 = pos + 1;
let tail: bool = !matches!(o.action, CliAction::Run);
let strict_utf8: bool = matches!(os, Os::Windows) || saw_unknown;
if strict_utf8 {
cli_check_utf8(arg_no, 0, rb)?;
}
pos += 1;
if literal {
if !tail {
o.files.push(rt::OsPath::from_bytes(rb));
}
continue;
}
if rt::bytes::eq(rb, b"--") {
literal = true;
} else if rt::bytes::eq(rb, b"-") {
if !tail {
o.files.push(rt::OsPath::from_str("-"));
}
} else if rb.len() > 2 && rb[0] == b'-' && rb[1] == b'-' {
let eq: u64 = rt::bytes::find_byte(rb, 2, rb.len() as u64, b'=');
let name: Str = cli_require_utf8(arg_no, 2, &rb[2..eq as usize])?;
let slot_opt: Option<u64> = match 'try_2: {
Ok(Some(match cli_long_of(&name, &rt::text(&[&"--", &name])) { Ok(v) => v, Err(e) => break 'try_2 Err(e) }))
} { Ok(v) => v, Err(SortFault::OptionError(msg)) => {
if eq < rb.len() as u64 {
cli_check_utf8(arg_no, eq + 1, &rb[(eq + 1) as usize..rb.len()])?;
}
if tail {
saw_unknown = true;
None
} else {
return Err(SortFault::OptionError(msg.clone()));
}
}, Err(e) => return Err(e), };
let Some(slot) = slot_opt else {
continue;
};
let opt = CLI_OPTIONS[slot as usize].opt;
let full = CLI_OPTIONS[slot as usize].name;
if matches!(opt, CliOpt::Check) && eq >= rb.len() as u64 {
if !tail {
cli_apply_flag(&mut o, &mut bits, opt)?;
}
} else if matches!(opt, CliOpt::Check) || cli_opt_takes_value(opt) {
if eq < rb.len() as u64 {
cli_consume_raw_value(&mut o, &mut bits, &mut has_batch, opt, &rb[(eq + 1) as usize..rb.len()], arg_no, eq + 1, limits, tail, strict_utf8)?;
} else if pos < raw.len() as u64 {
let vidx: u64 = pos;
pos += 1;
cli_consume_raw_value(&mut o, &mut bits, &mut has_batch, opt, &raw[vidx as usize], vidx + 1, 0, limits, tail, strict_utf8)?;
} else if !tail {
cli_fail_missing_arg(&rt::text(&[&"--", &full]))?;
}
} else {
if eq < rb.len() as u64 {
cli_check_utf8(arg_no, eq + 1, &rb[(eq + 1) as usize..rb.len()])?;
if !tail {
return Err(SortFault::OptionError(rt::text(&[&"option '--", &full, &"' doesn't allow an argument"])));
}
} else if !tail {
cli_apply_flag(&mut o, &mut bits, opt)?;
}
}
} else if rb.len() > 1 && rb[0] == b'-' {
let mut i: u64 = 1;
while i < rb.len() as u64 {
let c: u8 = rb[i as usize];
let opt: CliOpt = match cli_opt_of_short(c) {
Some(x) => x,
None => {
if tail {
cli_check_utf8(arg_no, 0, rb)?;
saw_unknown = true;
break;
}
let w: Str = cli_require_utf8(arg_no, 0, rb)?;
let bad: Str = if c >= 128 {
Str::from(&w[i as usize..w.len()])
} else {
Str::from(&w[i as usize..(i + 1) as usize])
};
return Err(SortFault::OptionError(rt::text(&[&"invalid option -- '", &bad, &"'"])));
},
};
if cli_opt_takes_value(opt) {
if i + 1 < rb.len() as u64 {
cli_consume_raw_value(&mut o, &mut bits, &mut has_batch, opt, &rb[(i + 1) as usize..rb.len()], arg_no, i + 1, limits, tail, strict_utf8)?;
} else if pos < raw.len() as u64 {
let vidx: u64 = pos;
pos += 1;
cli_consume_raw_value(&mut o, &mut bits, &mut has_batch, opt, &raw[vidx as usize], vidx + 1, 0, limits, tail, strict_utf8)?;
} else if !tail {
let flag_b: [u8; 1] = [c];
let flag: Str = bytes_to_str(&flag_b).unwrap_or_else(|_| Str::lit("?"));
cli_fail_missing_arg(&flag)?;
}
break;
}
if !tail {
cli_apply_flag(&mut o, &mut bits, opt)?;
}
i += 1;
}
} else if !tail {
o.files.push(rt::OsPath::from_bytes(rb));
}
}
if !matches!(o.action, CliAction::Run) {
return Ok(o);
}
if !has_batch {
o.batch_size = cli_default_batch(limits.max_batch, &o.prog_name)?;
}
let g: KeyFlags = o.global;
let mut uses_global: bool = o.keys.is_empty();
for i in 0..o.keys.len() as u64 {
if !o.keys[i as usize].flags.has_local_opts {
uses_global = true;
}
}
if uses_global {
if let Some(m) = cli_bits_fault(bits) {
return Err(SortFault::Usage(m));
}
}
for key in o.keys.iter_mut() {
if !key.flags.has_local_opts {
key.flags = g;
}
}
if !matches!(o.check, CheckMode::None) && o.files.len() > 1 {
let extra: Str = o.files[1].display_safe();
let flag: &str = if matches!(o.check, CheckMode::Quiet) {
"-C"
} else {
"-c"
};
return Err(SortFault::Usage(rt::text(&[&"extra operand '", &extra, &"' not allowed with ", &flag])));
}
if !matches!(o.check, CheckMode::None) && matches!(o.output_path, Some(_)) {
let msg: &str = if matches!(o.check, CheckMode::Quiet) {
"options '-Co' are incompatible"
} else {
"options '-co' are incompatible"
};
return Err(SortFault::Usage(rt::owned(&msg)));
}
Ok(o)
}

/// Parses raw OS-byte `argv[1..]` operands for the current target OS.
pub(crate) fn cli_parse_raw_args(prog: &str, raw: &[Bytes], seed: u64, limits: CliContext) -> Result<Options, SortFault> {
cli_parse_raw_args_for(target_os(), prog, raw, seed, limits)
}

/// Where `-b` (ignore leading blanks) applies when updating [[KeyFlags]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlankScope {
Both,
Start,
End,
}

/// Records one sort mode on `flags`. GNU allows `-R` with `-V` and compares randomly there,
/// so `Random` wins over any earlier mode; every other mode only replaces the default byte
/// order, and incompatible pairs are refused by [[cli_bits_fault]].
pub(crate) fn cli_apply_sort_mode(flags: &mut KeyFlags, bits: &mut u16, m: SortMode) {
if matches!(m, SortMode::Random) {
flags.mode = SortMode::Random;
} else if matches!(flags.mode, SortMode::Byte) {
flags.mode = m;
}
*bits |= cli_mode_bit(m);
}

/// Applies one ordering option from [[CLI_OPTIONS]] to `flags` and records its compatibility
/// bit in `bits`. Shared by global flags and `-k` per-key modifiers.
pub(crate) fn cli_apply_key_opt(flags: &mut KeyFlags, bits: &mut u16, opt: CliOpt, blanks: BlankScope) -> bool {
if let Some(m) = cli_opt_mode(opt) {
cli_apply_sort_mode(flags, bits, m);
return true;
}
match opt {
CliOpt::IgnoreLeadingBlanks => match blanks {
BlankScope::Both => {
flags.ignore_blanks_start = true;
flags.ignore_blanks_end = true;
},
BlankScope::Start => { flags.ignore_blanks_start = true; },
BlankScope::End => { flags.ignore_blanks_end = true; },
},
CliOpt::DictionaryOrder => { flags.dictionary = true; },
CliOpt::IgnoreCase => { flags.ignore_case = true; },
CliOpt::IgnoreNonprinting => { flags.ignore_nonprinting = true; },
CliOpt::Reverse => { flags.reverse = true; },
_ => return false,
}
*bits |= cli_opt_bit(opt);
true
}

/// Applies a valueless option: ordering flags flow through [[cli_apply_key_opt]].
pub(crate) fn cli_apply_flag(o: &mut Options, bits: &mut u16, opt: CliOpt) -> Result<(), SortFault> {
if cli_apply_key_opt(&mut o.global, bits, opt, BlankScope::Both) {
return Ok(());
}
match opt {
CliOpt::Check => cli_set_check(o, CheckMode::Diagnose),
CliOpt::CheckQuiet => cli_set_check(o, CheckMode::Quiet),
CliOpt::Merge => { { o.merge = true; }; Ok(()) },
CliOpt::Stable => { { o.stable = true; }; Ok(()) },
CliOpt::Unique => { { o.unique = true; }; Ok(()) },
CliOpt::ZeroTerminated => { { o.zero_terminated = true; }; Ok(()) },
CliOpt::Help => { { o.action = CliAction::Help; }; Ok(()) },
CliOpt::Version => { { o.action = CliAction::Version; }; Ok(()) },
_ => Err(SortFault::OptionError(Str::lit("option requires an argument"))),
}
}

/// Applies a raw byte-valued option (`-o`, `-T`, `-t`) or validates UTF-8 and applies text options.
pub(crate) fn cli_apply_raw_value(o: &mut Options, bits: &mut u16, opt: CliOpt, val_bytes: &[u8], arg_no: u64, offset: u64, limits: CliContext) -> Result<(), SortFault> {
match opt {
CliOpt::Output => {
let op: OsPath = rt::OsPath::from_bytes(val_bytes);
if let Some(prev) = &o.output_path && !(*prev == op) {
return Err(SortFault::Usage(Str::lit("multiple output files specified")));
}
o.output_path = Some(op);
Ok(())
},
CliOpt::TemporaryDirectory => { o.temp_dirs.push(rt::OsPath::from_bytes(val_bytes)); Ok(()) },
CliOpt::FieldSeparator => {
let s: u8 = cli_parse_raw_sep(val_bytes, arg_no, offset)?;
if let Some(prev) = o.sep && prev != s {
return Err(SortFault::Usage(Str::lit("incompatible tabs")));
}
o.sep = Some(s);
Ok(())
},
_ => {
let val: Str = cli_require_utf8(arg_no, offset, val_bytes)?;
cli_apply_value(o, bits, opt, &val, limits)
},
}
}

/// Applies an option that carries a validated UTF-8 value and records its ordering bits.
pub(crate) fn cli_apply_value(o: &mut Options, bits: &mut u16, opt: CliOpt, val: &str, limits: CliContext) -> Result<(), SortFault> {
match opt {
CliOpt::Key => { o.keys.push(cli_parse_key(val)?); Ok(()) },
CliOpt::BufferSize => {
let bytes = cli_parse_size(val, limits.physical)?;
let n: u64 = if bytes == 0 {
1
} else {
bytes
};
if n > o.buffer_size {
o.buffer_size = n;
};
Ok(())
},
CliOpt::Sort => {
let m: SortMode = cli_mode_word(val)?;
cli_apply_sort_mode(&mut o.global, bits, m);
Ok(())
},
CliOpt::Parallel => { { o.parallel = cli_parse_parallel(val)?; }; Ok(()) },
CliOpt::BatchSize => { { o.batch_size = cli_parse_batch(val, limits.max_batch, &o.prog_name)?; }; Ok(()) },
CliOpt::Check => {
if !val.is_empty() && ("quiet".starts_with(val) || "silent".starts_with(val)) {
cli_set_check(o, CheckMode::Quiet)
} else if !val.is_empty() && "diagnose-first".starts_with(val) {
cli_set_check(o, CheckMode::Diagnose)
} else {
let why: &str = if val.is_empty() {
"ambiguous"
} else {
"invalid"
};
Err(SortFault::Choice { msg: rt::text(&[&why, &" argument '", &val, &"' for '--check'"]), valid: Str::lit("  - 'quiet', 'silent'\n  - 'diagnose-first'") })
}
},
_ => Err(SortFault::Usage(Str::lit("option does not take an argument"))),
}
}

/// Selects `-c` or `-C`; asking for both is the same refusal GNU prints.
pub(crate) fn cli_set_check(o: &mut Options, m: CheckMode) -> Result<(), SortFault> {
let same: bool = (matches!(o.check, CheckMode::Diagnose) && matches!(m, CheckMode::Diagnose)) || (matches!(o.check, CheckMode::Quiet) && matches!(m, CheckMode::Quiet));
if !matches!(o.check, CheckMode::None) && !same {
return Err(SortFault::Usage(Str::lit("options '-cC' are incompatible")));
}
o.check = m;
Ok(())
}

/// Parses one GNU `-k KEYDEF`: `F[.C][OPTS][,F[.C][OPTS]]`.
pub(crate) fn cli_parse_key(def: &str) -> Result<KeySpec, SortFault> {
let mut flags: KeyFlags = KeyFlags { mode: SortMode::Byte, reverse: false, ignore_case: false, ignore_blanks_start: false, ignore_blanks_end: false, dictionary: false, ignore_nonprinting: false, has_local_opts: false };
let mut bits: u16 = 0;
let mut at: u64 = 0;
let start_field: u64 = cli_read_u64(def, &mut at, "at field start")?;
if start_field == 0 {
return Err(SortFault::Usage(rt::text(&[&"field number is zero: invalid field specification '", &def, &"'"])));
}
let mut start_char: u64 = 0;
if at < def.len() as u64 && def.as_bytes()[at as usize] == b'.' {
at += 1;
let c: u64 = cli_read_u64(def, &mut at, "after '.'")?;
if c == 0 {
return Err(SortFault::Usage(rt::text(&[&"character offset is zero: invalid field specification '", &def, &"'"])));
}
start_char = c;
}
cli_parse_key_mods(def, &mut at, &mut flags, &mut bits, BlankScope::Start);
if at < def.len() as u64 && def.as_bytes()[at as usize] != b',' {
return Err(SortFault::Usage(rt::text(&[&"stray character in field spec: invalid field specification '", &def, &"'"])));
}
let mut end_field: u64 = 0;
let mut end_char: u64 = 0;
if at < def.len() as u64 {
at += 1;
end_field = cli_read_u64(def, &mut at, "after ','")?;
if end_field == 0 {
return Err(SortFault::Usage(rt::text(&[&"field number is zero: invalid field specification '", &def, &"'"])));
}
if at < def.len() as u64 && def.as_bytes()[at as usize] == b'.' {
at += 1;
end_char = cli_read_u64(def, &mut at, "after '.'")?;
}
cli_parse_key_mods(def, &mut at, &mut flags, &mut bits, BlankScope::End);
if at < def.len() as u64 {
return Err(SortFault::Usage(rt::text(&[&"stray character in field spec: invalid field specification '", &def, &"'"])));
}
}
if let Some(m) = cli_bits_fault(bits) {
return Err(SortFault::Usage(m));
}
Ok(KeySpec { start_field, start_char, end_field, end_char, flags })
}

/// Reads the ordering modifiers of one key part into `flags`. Only the eleven
/// [[CLI_KEY_MODS]] letters count; each one flows through [[cli_apply_key_opt]].
pub(crate) fn cli_parse_key_mods(def: &str, at: &mut u64, flags: &mut KeyFlags, bits: &mut u16, blanks: BlankScope) {
while *at < def.len() as u64 {
let Some(opt) = cli_key_mod(def.as_bytes()[*at as usize]) else {
return;
};
if cli_apply_key_opt(flags, bits, opt, blanks) {
flags.has_local_opts = true;
}
*at += 1;
}
}

/// The option the `-k` ordering letter `c` names, or `None` when `c` ends the
/// modifier run. Every entry's bit, mode and field effect comes from [[CLI_OPTIONS]].
pub(crate) fn cli_key_mod(c: u8) -> Option<CliOpt> {
for &letter in CLI_KEY_MODS.iter() {
if letter == c {
return cli_opt_of_short(c);
}
}
None
}

/// Field positions saturate past any possible record. For a byte count
/// the same overflow is an error, even with an unscaled `b` suffix.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CliCount {
pub(crate) value: u64,
pub(crate) overflow: bool,
}

pub(crate) fn cli_digits(s: &str, at: &mut u64) -> Option<CliCount> {
while *at < s.len() as u64 && rt::bytes::is_space(s.as_bytes()[*at as usize]) {
*at += 1;
}
if *at < s.len() as u64 && s.as_bytes()[*at as usize] == b'+' {
*at += 1;
}
let first = *at;
let mut n: u64 = 0;
let mut overflow = false;
while *at < s.len() as u64 && s.as_bytes()[*at as usize].is_ascii_digit() {
let d = (s.as_bytes()[*at as usize] - b'0') as u64;
if n > (u64::MAX - d) / 10 {
overflow = true;
n = u64::MAX;
} else {
n = n * 10 + d;
}
*at += 1;
}
if *at == first {
None
} else {
Some(CliCount { value: n, overflow })
}
}

pub(crate) fn cli_read_u64(s: &str, at: &mut u64, at_label: &str) -> Result<u64, SortFault> {
let first = *at;
let Some(n) = cli_digits(s, at) else {
let tail = &s[first as usize..s.len()];
return Err(SortFault::Usage(rt::text(&[&"invalid number ", &at_label, &": invalid count at start of '", &tail, &"'"])));
};
Ok(n.value)
}

/// GNU's incompatible-combination check over ordering bits, or `None` when the set is legal.
pub(crate) fn cli_bits_fault(bits: u16) -> Option<Str> {
let numeric: u64 = cli_numeric_count(bits);
let month: bool = (bits & CLI_BIT_M) != 0;
let random: bool = (bits & CLI_BIT_R) != 0;
let version: bool = (bits & CLI_BIT_V) != 0;
let dict: bool = (bits & CLI_BIT_D) != 0;
let nonprint: bool = (bits & CLI_BIT_I) != 0;
let mut bad: bool = numeric > 1;
if numeric == 1 && (month || random || version || dict || nonprint) {
bad = true;
}
if month && (random || version || dict || nonprint) {
bad = true;
}
if !bad {
return None;
}
let mut chars: Str = Str::with_capacity(9);
if dict {
rt::text::push_byte(&mut chars, b'd');
}
if (bits & CLI_BIT_F) != 0 {
rt::text::push_byte(&mut chars, b'f');
}
if (bits & CLI_BIT_G) != 0 {
rt::text::push_byte(&mut chars, b'g');
}
if (bits & CLI_BIT_H) != 0 {
rt::text::push_byte(&mut chars, b'h');
}
if nonprint && !dict {
rt::text::push_byte(&mut chars, b'i');
}
if month {
rt::text::push_byte(&mut chars, b'M');
}
if (bits & CLI_BIT_N) != 0 {
rt::text::push_byte(&mut chars, b'n');
}
if random {
rt::text::push_byte(&mut chars, b'R');
}
if version {
rt::text::push_byte(&mut chars, b'V');
}
Some(rt::text(&[&"options '-", &chars, &"' are incompatible"]))
}

/// How many of `-n`, `-g`, and `-h` are set (more than one is incompatible).
pub(crate) fn cli_numeric_count(bits: u16) -> u64 {
let mut n: u64 = 0;
if (bits & CLI_BIT_N) != 0 {
n += 1;
}
if (bits & CLI_BIT_G) != 0 {
n += 1;
}
if (bits & CLI_BIT_H) != 0 {
n += 1;
}
n
}

/// The ordering bit a global sort mode contributes to the compatibility set.
pub(crate) fn cli_mode_bit(m: SortMode) -> u16 {
match m {
SortMode::Numeric => CLI_BIT_N,
SortMode::GeneralNumeric => CLI_BIT_G,
SortMode::HumanNumeric => CLI_BIT_H,
SortMode::Month => CLI_BIT_M,
SortMode::Random => CLI_BIT_R,
SortMode::Version => CLI_BIT_V,
SortMode::Byte => 0,
}
}

/// Parses one `--sort=WORD` value.
pub(crate) fn cli_mode_word(word: &str) -> Result<SortMode, SortFault> {
if !word.is_empty() && "general-numeric".starts_with(word) {
return Ok(SortMode::GeneralNumeric);
}
if !word.is_empty() && "human-numeric".starts_with(word) {
return Ok(SortMode::HumanNumeric);
}
if !word.is_empty() && "month".starts_with(word) {
return Ok(SortMode::Month);
}
if !word.is_empty() && "numeric".starts_with(word) {
return Ok(SortMode::Numeric);
}
if !word.is_empty() && "random".starts_with(word) {
return Ok(SortMode::Random);
}
if !word.is_empty() && "version".starts_with(word) {
return Ok(SortMode::Version);
}
let why: &str = if word.is_empty() {
"ambiguous"
} else {
"invalid"
};
Err(SortFault::Choice { msg: rt::text(&[&why, &" argument '", &word, &"' for '--sort'"]), valid: Str::lit("  - 'general-numeric'\n  - 'human-numeric'\n  - 'month'\n  - 'numeric'\n  - 'random'\n  - 'version'") })
}

/// A bundled short spelling.
pub(crate) fn cli_opt_of_short(c: u8) -> Option<CliOpt> {
if c == b'C' {
return Some(CliOpt::CheckQuiet);
}
for s in CLI_OPTIONS.iter() {
if s.short == c && c != 0 {
return Some(s.opt);
}
}
None
}

/// Whether `opt` consumes a value (from the rest of its word or from the next word).
/// `-C` is a `-c` alias with no row of its own, so a miss answers `false`.
pub(crate) fn cli_opt_takes_value(opt: CliOpt) -> bool {
for s in CLI_OPTIONS.iter() {
if s.opt == opt {
return s.takes_value;
}
}
false
}

/// The ordering bit a valueless filter records, or 0.
pub(crate) fn cli_opt_bit(opt: CliOpt) -> u16 {
for s in CLI_OPTIONS.iter() {
if s.opt == opt {
return s.bit;
}
}
0
}

/// The global sort mode a flag selects, or `None` when it selects none.
pub(crate) fn cli_opt_mode(opt: CliOpt) -> Option<SortMode> {
for s in CLI_OPTIONS.iter() {
if s.opt == opt {
return s.mode;
}
}
None
}

/// An exact name wins even when it also prefixes another option.
pub(crate) fn cli_long_of(name: &str, word: &str) -> Result<u64, SortFault> {
let mut hits: u64 = 0;
let mut best: u64 = 0;
for i in 0..CLI_OPTIONS.len() as u64 {
let full = CLI_OPTIONS[i as usize].name;
if full.starts_with(name) {
hits += 1;
best = i;
if name == full {
hits = 1;
break;
}
}
}
if hits > 1 {
let mut msg = rt::text(&[&"option '", &word, &"' is ambiguous; possibilities:"]);
for s in CLI_OPTIONS.iter() {
let full = s.name;
if full.starts_with(name) {
msg.push_str(&rt::text(&[&" '--", &full, &"'"]));
}
}
return Err(SortFault::OptionError(msg));
}
if hits == 0 || matches!(CLI_OPTIONS[best as usize].opt, CliOpt::Reserved) {
return Err(SortFault::OptionError(rt::text(&[&"unrecognized option '", &word, &"'"])));
}
Ok(best)
}

/// Parses `-t SEP`: exactly one raw byte, with `\0` (backslash zero) naming NUL.
pub(crate) fn cli_parse_raw_sep(val_bytes: &[u8], arg_no: u64, offset: u64) -> Result<u8, SortFault> {
if val_bytes.is_empty() {
return Err(SortFault::Usage(Str::lit("empty tab")));
}
if val_bytes.len() == 1 {
return Ok(val_bytes[0]);
}
if rt::bytes::eq(val_bytes, b"\\0") {
return Ok(0);
}
let val: Str = cli_require_utf8(arg_no, offset, val_bytes)?;
Err(SortFault::Usage(rt::text(&[&"multi-character tab '", &val, &"'"])))
}

/// `-S` defaults to KiB. A standalone magnitude letter has an implicit
/// count of one. Unlike an omitted -S, zero requests the minimum buffer.
pub(crate) fn cli_parse_size(val: &str, physical: u64) -> Result<u64, SortFault> {
let mut at: u64 = 0;
let parsed = match cli_digits(val, &mut at) {
Some(count) => count,
None => {
if at != 0 || val.is_empty() || val.as_bytes()[0] >= 128 || !rt::text::contains("kKmMgGtTPEZYRQ", &val[..1]) {
return Err(SortFault::Usage(rt::text(&[&"invalid -S argument '", &val, &"'"])));
}
CliCount { value: 1, overflow: false }
},
};
let n = parsed.value;
if at == val.len() as u64 {
return cli_shift_size(n, 10, val);
}
let suffix = val.as_bytes()[at as usize];
if at + 1 < val.len() as u64 {
return Err(SortFault::Usage(rt::text(&[&"invalid suffix in -S argument '", &val, &"'"])));
}
if suffix == b'%' {
let whole = n / 100;
let rem = n % 100;
let rest = (physical / 100) * rem + (physical % 100) * rem / 100;
if whole > (u64::MAX - rest) / physical {
return Err(SortFault::Usage(rt::text(&[&"-S argument '", &val, &"' too large"])));
}
return Ok(whole * physical + rest);
}
if suffix == b'b' && !parsed.overflow {
return Ok(n);
}
let shift: u64 = match suffix {
b'K' | b'k' => 10,
b'M' | b'm' => 20,
b'G' | b'g' => 30,
b'T' | b't' => 40,
b'P' => 50,
b'E' => 60,
b'Z' | b'Y' | b'Q' | b'R' => {
if n == 0 {
return Ok(0);
}
return Err(SortFault::Usage(rt::text(&[&"-S argument '", &val, &"' too large"])));
},
_ => return Err(SortFault::Usage(rt::text(&[&"invalid suffix in -S argument '", &val, &"'"]))),
};
cli_shift_size(n, shift, val)
}

pub(crate) fn cli_shift_size(n: u64, shift: u64, val: &str) -> Result<u64, SortFault> {
if n > (u64::MAX >> shift) {
return Err(SortFault::Usage(rt::text(&[&"-S argument '", &val, &"' too large"])));
}
Ok(n << shift)
}

pub(crate) fn cli_count(val: &str, flag: &str) -> Result<u64, SortFault> {
let mut at: u64 = 0;
let Some(n) = cli_digits(val, &mut at) else {
return Err(SortFault::Usage(rt::text(&[&"invalid ", &flag, &" argument '", &val, &"'"])));
};
if at < val.len() as u64 {
return Err(SortFault::Usage(rt::text(&[&"invalid suffix in ", &flag, &" argument '", &val, &"'"])));
}
Ok(n.value)
}

pub(crate) fn cli_parse_parallel(val: &str) -> Result<u64, SortFault> {
let n = cli_count(val, "--parallel")?;
if n == 0 {
return Err(SortFault::Usage(Str::lit("number in parallel must be nonzero")));
}
Ok(n)
}

pub(crate) fn cli_check_batch_val(val: &str, n: u64, limit: u64, prog: &str) -> Result<u64, SortFault> {
if n < CLI_MIN_BATCH {
return Err(SortFault::Usage(rt::text(&[&"invalid --batch-size argument '", &val, &"'\n", &prog, &": minimum --batch-size argument is '", &CLI_MIN_BATCH, &"'"])));
}
if n > limit {
return Err(SortFault::Usage(rt::text(&[&"--batch-size argument '", &val, &"' too large\n", &prog, &": maximum --batch-size argument with current rlimit is ", &limit])));
}
Ok(n)
}

pub(crate) fn cli_default_batch(limit: u64, prog: &str) -> Result<u64, SortFault> {
if limit < CLI_MIN_BATCH {
cli_check_batch_val(&rt::text(&[&CLI_MIN_BATCH]), CLI_MIN_BATCH, limit, prog)
} else if CLI_DEFAULT_BATCH < limit {
Ok(CLI_DEFAULT_BATCH)
} else {
Ok(limit)
}
}

pub(crate) fn cli_parse_batch(val: &str, limit: u64, prog: &str) -> Result<u64, SortFault> {
let n = cli_count(val, "--batch-size")?;
cli_check_batch_val(val, n, limit, prog)
}
