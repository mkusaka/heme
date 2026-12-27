//! `apps/bsed/types.blood`.
use crate::*;

pub const IO_BUF_CAP: u64 = 262144;

/// Fatal `bsed` diagnostic: exit code `2` for invalid command-line usage, script/regex syntax or
/// step-limit failures, and unreadable input files; `4` for fatal stream/file I/O, temp/rename, or
/// undefined-label errors.
#[derive(Clone, Debug)]
pub struct SedError {
pub msg: Str,
pub code: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegexDialect {
Bre,
Ere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineSep {
Newline,
Nul,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunMode {
Combined,
Separate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buffering {
Buffered,
Unbuffered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegexId {
pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubstId {
pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LutId {
pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextId {
pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteFileId {
pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadFileId {
pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadLineFileId {
pub raw: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegexFlags {
pub icase: bool,
pub multiline: bool,
pub null_data: bool,
pub posix: bool,
}

#[derive(Debug)]
pub enum ScriptSource {
Expr(Bytes),
File(Str),
}

#[derive(Debug)]
pub struct CliConfig {
pub quiet: bool,
pub dialect: RegexDialect,
pub in_place: Option<Str>,
pub mode: RunMode,
pub sep: LineSep,
pub buffering: Buffering,
pub posix: bool,
pub line_wrap: u64,
pub scripts: Vec<ScriptSource>,
pub files: Vec<Str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CliOutcomeKind {
Run,
Help,
Version,
}

#[derive(Debug)]
pub struct CliOutcome {
pub kind: CliOutcomeKind,
pub cfg: CliConfig,
}

/// Compiled regex handle stored in `Program.regexes`.
#[derive(Debug)]
pub enum RegexEngine {
Literal { needle: Bytes, icase: bool },
AnchorStart,
AnchorEnd,
ByteClassPlus { table: [u8; 256], is_range: bool, range_lo: u8, range_hi: u8, matcher: heme_regex::Matcher, pike: heme_regex::Pike },
PivotPair { pivot: u8, left_table: [u8; 256], right_table: [u8; 256], left_group: u8, right_group: u8, matcher: heme_regex::Matcher, pike: heme_regex::Pike },
Dfa { matcher: heme_regex::Matcher, pike: heme_regex::Pike, pike_end: Option<heme_regex::Pike>, anchored_start: bool, icase: bool, multiline: bool },
Pcre { matcher: heme_regex::PcreMatcher, icase: bool, multiline: bool },
}

#[derive(Debug)]
pub struct CompiledRegex {
pub engine: RegexEngine,
pub num_groups: u8,
pub has_captures: bool,
pub icase: bool,
pub multiline: bool,
pub nul_multiline: bool,
pub anchored_start: bool,
pub anchored_end: bool,
pub prefilter_lit: Bytes,
pub cap1_wrap: Option<(u64, u64)>,
pub exact_prefix_lit: bool,
pub trim_mode: u8,
pub trim_table: Vec<u8>,
pub pfx_class_lo: u8,
pub pfx_class_hi: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddrKind {
Line(u64),
Last,
Step { first: u64, step: u64 },
Regex(Option<RegexId>),
RelPlus(u64),
RelMult(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddrSpec {
Any,
One(AddrKind),
Range { a1: AddrKind, a2: AddrKind, slot: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddrRange {
pub spec: AddrSpec,
pub negated: bool,
}

impl AddrRange {
pub fn is_unaddressed(self) -> bool {
matches!(self.spec, AddrSpec::Any) && !self.negated
}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangeState {
pub active: bool,
pub end_line: u64,
pub hit_zero: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
No,
Inside,
End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseMod {
UpperNext,
LowerNext,
UpperAll,
LowerAll,
EndCase,
}

#[derive(Debug)]
pub enum ReplPart {
Literal(Bytes),
WholeMatch,
Group(u8),
Case(CaseMod),
}

#[derive(Debug)]
pub struct SubstCmd {
pub re: Option<RegexId>,
pub repl: Vec<ReplPart>,
pub global: bool,
pub nth: u64,
pub print: bool,
pub write_file: Option<WriteFileId>,
pub icase: bool,
pub multiline: bool,
pub max_group: u8,
pub is_plain_literal: bool,
pub plain_repl: Bytes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
JumpIfNo(u32),
Subst(SubstId),
Translit(LutId),
Delete,
DeleteFirstLine,
Print,
PrintFirstLine,
Next,
NextAppend,
HoldCopy,
HoldAppend,
GetCopy,
GetAppend,
Exchange,
LineNum,
List(u64),
Append(Option<TextId>),
Insert(Option<TextId>),
Change(Option<TextId>),
Quit(u8),
QuitSilent(u8),
ReadFile(ReadFileId),
ReadLine(ReadLineFileId),
WriteFile(WriteFileId),
WriteFirstLine(WriteFileId),
Branch(u32),
TestBranch(u32),
TestFailBranch(u32),
FileName,
ClearPS,
Nop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instr {
pub addr: AddrRange,
pub op: Op,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineSliceOp {
PrintRange,
DeleteRange,
QuitAt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterAction {
DeleteMatch,
PrintMatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FastShift {
pub lo: u8,
pub hi: u8,
pub delta: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FastPlan {
None,
/// Fast Path A: one or more chained global literal s/pat/repl/g commands.
GlobalLiteralChain,
/// Fast Path B: single/fused whole-buffer y/src/dst/ LUT transform.
WholeTranslit { lut_id: LutId, shift: Option<FastShift> },
/// Fast Path C: whole-buffer /pat/d or -n /pat/p line filtering.
LineFilter { re: RegexId, action: FilterAction },
/// Fast Path D: whole-buffer line-number slice (N,Mp / N,Md / Nq).
LineSlice { op: LineSliceOp, start_line: u64, end_line: u64, quit_code: u8 },
/// Fast Path E1: single unaddressed global regex substitution.
SingleRegexSubst(SubstId),
/// Fast Path E3: single regex-addressed substitution (`/re/s/.../` or `/re/!s/.../`).
AddressedSingleSubst { subst_id: SubstId, addr_re: RegexId, negated: bool },
/// Fast Path E2: linear single-line pipeline (s///, y///, /re/d, /re/p).
LinearPipeline,
/// Fast Path F: pair-line join (`N;s/\n/repl/`).
PairJoin(SubstId),
/// Fast Path G: identity passthrough (`''`, `-n p`) or line duplication (`p`).
Identity(bool),
/// Fast Path H: literal regex range filter (`/START/,/END/d`, `-n /START/,/END/p`).
LineRangeFilter { re1: RegexId, re2: RegexId, action: FilterAction },
}

#[derive(Debug)]
pub struct Program {
pub instrs: Vec<Instr>,
pub regexes: Vec<CompiledRegex>,
pub substs: Vec<SubstCmd>,
pub luts: Vec<[u8; 256]>,
pub texts: Vec<Bytes>,
pub write_files: Vec<Str>,
pub read_files: Vec<Str>,
pub read_line_files: Vec<Str>,
pub num_range_slots: u32,
pub quiet: bool,
pub uses_last_addr: bool,
pub fast_plan: FastPlan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteStatus {
Ok,
BrokenPipe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamResult {
pub code: u8,
pub had_io_error: bool,
pub quit: bool,
}

pub(crate) fn sep_byte(sep: LineSep) -> u8 {
match sep {
LineSep::Newline => b'\n',
LineSep::Nul => 0,
}
}

pub(crate) fn make_error(msg: &str) -> SedError {
SedError { msg: rt::owned(&msg), code: 2 }
}

pub(crate) fn make_error_code(msg: &str, code: u8) -> SedError {
SedError { msg: rt::owned(&msg), code }
}

pub(crate) fn empty_program(quiet: bool) -> Program {
Program { instrs: Vec::new(), regexes: Vec::new(), substs: Vec::new(), luts: Vec::new(), texts: Vec::new(), write_files: Vec::new(), read_files: Vec::new(), read_line_files: Vec::new(), num_range_slots: 0, quiet, uses_last_addr: false, fast_plan: FastPlan::None }
}
