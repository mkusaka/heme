//! `apps/bbench/binary/isa.blood`.
use crate::*;

/// Counts gathered from streaming x86-64 disassembly (`llvm-objdump` / `objdump`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct IsaCounts {
pub(crate) zmm_insns: u64,
pub(crate) ymm_insns: u64,
pub(crate) disasm_lines: u64,
}
rt::shown_piece!(IsaCounts);
impl std::fmt::Display for IsaCounts {
fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
write!(f, "IsaCounts {{ zmm_insns: {}, ymm_insns: {}, disasm_lines: {} }}", self.zmm_insns, self.ymm_insns, self.disasm_lines)
}
}

/// Line-prefix phase for [[IsaScanner]] (`^\s*[0-9a-fA-F]+:[\t ]`).
#[derive(Clone, Copy, Debug)]
pub(crate) enum IsaLinePhase {
LeadWs,
AddrHex,
AfterColon,
Body,
Comment,
Skip,
}

/// Constant-space streaming scanner over AT&T-syntax `objdump -d --no-show-raw-insn` output.
/// Counts instruction lines (`^\s*[0-9a-fA-F]+:`) and how many distinct instructions reference
/// `%zmm0..31` or `%ymm0..31` (case-insensitive, word-bounded, ignoring `#` comments, labels, and
/// inline `<...>` symbol annotations).
#[derive(Clone, Copy, Debug)]
pub(crate) struct IsaScanner {
pub(crate) phase: IsaLinePhase,
pub(crate) has_mnemonic: bool,
pub(crate) line_has_zmm: bool,
pub(crate) line_has_ymm: bool,
pub(crate) prev_ident: bool,
/// `0` idle, `1` `%`, `2` `%z`, `3` `%zm`, `4` `%zmm`, `5` `%zmm<d>+`,
/// `6` `%y`, `7` `%ym`, `8` `%ymm`, `9` `%ymm<d>+`.
pub(crate) tok: u8,
pub(crate) reg_idx: u8,
pub(crate) angle_depth: u32,
pub(crate) zmm_insns: u64,
pub(crate) ymm_insns: u64,
pub(crate) disasm_lines: u64,
}

pub(crate) fn isa_scanner_new() -> IsaScanner {
IsaScanner { phase: IsaLinePhase::LeadWs, has_mnemonic: false, line_has_zmm: false, line_has_ymm: false, prev_ident: false, tok: 0, reg_idx: 0, angle_depth: 0, zmm_insns: 0, ymm_insns: 0, disasm_lines: 0 }
}

pub(crate) fn isa_is_ident_byte(b: u8) -> bool {
(b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || (b >= b'0' && b <= b'9') || b == b'_' || b == b'%'
}

pub(crate) fn isa_push_reg_digit(cur: u8, digit: u8) -> u8 {
if cur < 20 && digit <= 9 {
cur * 10 + digit
} else {
255
}
}

pub(crate) fn isa_commit_tok(s: &mut IsaScanner) {
if s.tok == 5 && s.reg_idx < 32 {
s.line_has_zmm = true;
} else if s.tok == 9 && s.reg_idx < 32 {
s.line_has_ymm = true;
}
s.tok = 0;
s.reg_idx = 0;
}

pub(crate) fn isa_flush_line(s: &mut IsaScanner) {
isa_commit_tok(s);
if s.has_mnemonic && (matches!(s.phase, IsaLinePhase::Body) || matches!(s.phase, IsaLinePhase::Comment)) {
if s.disasm_lines < u64::MAX {
s.disasm_lines += 1;
}
if s.line_has_zmm && s.zmm_insns < u64::MAX {
s.zmm_insns += 1;
}
if s.line_has_ymm && s.ymm_insns < u64::MAX {
s.ymm_insns += 1;
}
}
s.phase = IsaLinePhase::LeadWs;
s.has_mnemonic = false;
s.line_has_zmm = false;
s.line_has_ymm = false;
s.prev_ident = false;
s.tok = 0;
s.reg_idx = 0;
s.angle_depth = 0;
}

pub(crate) fn isa_feed_body_byte(s: &mut IsaScanner, b: u8) {
if b == b'#' {
isa_commit_tok(s);
s.phase = IsaLinePhase::Comment;
return;
}
if b == b'<' {
if s.angle_depth == 0 {
isa_commit_tok(s);
s.prev_ident = false;
s.has_mnemonic = true;
}
if s.angle_depth < 65_535 {
s.angle_depth += 1;
}
return;
}
if s.angle_depth > 0 {
if b == b'>' {
s.angle_depth -= 1;
s.prev_ident = false;
}
return;
}
if b != b' ' && b != b'\t' && b != b'\r' {
s.has_mnemonic = true;
}
let ident: bool = isa_is_ident_byte(b);
let lo: u8 = if b >= b'A' && b <= b'Z' {
b + 32
} else {
b
};
if s.tok == 0 {
if b == b'%' && !s.prev_ident {
s.tok = 1;
}
} else if s.tok == 1 {
if lo == b'z' {
s.tok = 2;
} else if lo == b'y' {
s.tok = 6;
} else {
s.tok = 0;
}
} else if s.tok == 2 {
if lo == b'm' {
s.tok = 3;
} else {
s.tok = 0;
}
} else if s.tok == 3 {
if lo == b'm' {
s.tok = 4;
} else {
s.tok = 0;
}
} else if s.tok == 4 {
if b >= b'0' && b <= b'9' {
s.tok = 5;
s.reg_idx = b - b'0';
} else {
s.tok = 0;
}
} else if s.tok == 5 {
if b >= b'0' && b <= b'9' {
s.reg_idx = isa_push_reg_digit(s.reg_idx, b - b'0');
} else if !ident {
if s.reg_idx < 32 {
s.line_has_zmm = true;
}
s.tok = 0;
s.reg_idx = 0;
} else {
s.tok = 0;
s.reg_idx = 0;
}
} else if s.tok == 6 {
if lo == b'm' {
s.tok = 7;
} else {
s.tok = 0;
}
} else if s.tok == 7 {
if lo == b'm' {
s.tok = 8;
} else {
s.tok = 0;
}
} else if s.tok == 8 {
if b >= b'0' && b <= b'9' {
s.tok = 9;
s.reg_idx = b - b'0';
} else {
s.tok = 0;
}
} else if s.tok == 9 {
if b >= b'0' && b <= b'9' {
s.reg_idx = isa_push_reg_digit(s.reg_idx, b - b'0');
} else if !ident {
if s.reg_idx < 32 {
s.line_has_ymm = true;
}
s.tok = 0;
s.reg_idx = 0;
} else {
s.tok = 0;
s.reg_idx = 0;
}
}
s.prev_ident = ident;
}

/// Feeds an arbitrary chunk of disassembly bytes into `s`.
pub(crate) fn isa_scanner_feed(s: &mut IsaScanner, chunk: &[u8]) {
let n: u64 = chunk.len() as u64;
for i in 0..n {
let b: u8 = chunk[i as usize];
if b == b'\n' {
isa_flush_line(s);
continue;
}
if b == b'\r' {
continue;
}
match s.phase {
IsaLinePhase::LeadWs => {
if b == b' ' || b == b'\t' {} else if rt::text::is_ascii_hexdigit(b) {
s.phase = IsaLinePhase::AddrHex;
} else {
s.phase = IsaLinePhase::Skip;
}
},
IsaLinePhase::AddrHex => {
if rt::text::is_ascii_hexdigit(b) {} else if b == b':' {
s.phase = IsaLinePhase::AfterColon;
} else {
s.phase = IsaLinePhase::Skip;
}
},
IsaLinePhase::AfterColon => {
if b == b'\t' || b == b' ' {
s.phase = IsaLinePhase::Body;
} else {
s.phase = IsaLinePhase::Skip;
}
},
IsaLinePhase::Body => isa_feed_body_byte(s, b),
IsaLinePhase::Comment | IsaLinePhase::Skip => {},
}
}
}

/// Finalizes `s` (flushing any trailing line without `\n`) and returns totals.
pub(crate) fn isa_scanner_finish(s: &mut IsaScanner) -> IsaCounts {
isa_flush_line(s);
IsaCounts { zmm_insns: s.zmm_insns, ymm_insns: s.ymm_insns, disasm_lines: s.disasm_lines }
}

/// Disassembler kind resolved from `PATH`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ObjdumpKind {
LlvmObjdump,
Objdump,
}

pub(crate) fn objdump_kind_name(k: ObjdumpKind) -> Str {
match k {
ObjdumpKind::LlvmObjdump => Str::lit("llvm-objdump"),
ObjdumpKind::Objdump => Str::lit("objdump"),
}
}

/// How an empty segment inside a non-empty `PATH` string (e.g. `:bin` or `/usr/bin:`) is handled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EmptyPathSegment {
Skip,
CurrentDir,
}

/// Resolves an executable `prog` on `path_env` relative to `cwd` (for relative Unix `PATH` entries),
/// verifying effective POSIX execute permission on non-Windows hosts so a non-executable regular
/// file earlier in `PATH` is skipped.
pub(crate) fn resolve_executable_on_path_with(prog: &str, path_env: &str, cwd: &Option<Str>, target_os: u8, empty_seg: EmptyPathSegment, canon: CanonPolicy) -> Option<Str> {
if prog.is_empty() || path_env.is_empty() {
return None;
}
let delim: &str = if target_os == 2 {
";"
} else {
":"
};
for dir in rt::text::split(path_env, delim).iter() {
let eff_dir: Str = if dir.is_empty() {
if target_os == 2 || matches!(empty_seg, EmptyPathSegment::Skip) {
continue;
}
join_cwd_for(cwd, ".", target_os)
} else {
if target_os == 2 && !is_abs_path_for(dir, 2) {
continue;
}
if target_os == 2 {
rt::owned(&dir)
} else {
join_cwd_for(cwd, dir, target_os)
}
};
let full: Str = if eff_dir.ends_with("/") || (target_os == 2 && eff_dir.ends_with("\\")) {
rt::text(&[&eff_dir, &prog])
} else {
rt::text(&[&eff_dir, &"/", &prog])
};
if target_os == 2 {
if let Some(found) = probe_regular_binary_for(&full, 2) {
return apply_canon_policy(&found, canon);
}
} else if is_executable_file(&full) {
return apply_canon_policy(&full, canon);
}
}
None
}

pub(crate) fn resolve_executable_on_path_in_for(prog: &str, path_env: &str, cwd: &Option<Str>, target_os: u8, empty_seg: EmptyPathSegment) -> Option<Str> {
resolve_executable_on_path_with(prog, path_env, cwd, target_os, empty_seg, CanonPolicy::Fallback)
}

/// Resolves an executable `prog` on `path_env`, verifying effective POSIX execute permission on
/// non-Windows hosts so a non-executable regular file earlier in `PATH` is skipped.
pub(crate) fn resolve_executable_on_path_for(prog: &str, path_env: &str, target_os: u8) -> Option<Str> {
resolve_executable_on_path_in_for(prog, path_env, &None, target_os, EmptyPathSegment::Skip)
}

/// Finds `llvm-objdump` or `objdump` on `path_env`, skipping non-executable regular files.
pub(crate) fn find_objdump_tool(path_env: &str) -> Option<(Str, ObjdumpKind)> {
let os_tag: u8 = target_os() as u8;
if let Some(found) = resolve_executable_on_path_for("llvm-objdump", path_env, os_tag) {
return Some((found, ObjdumpKind::LlvmObjdump));
}
if let Some(found) = resolve_executable_on_path_for("objdump", path_env, os_tag) {
return Some((found, ObjdumpKind::Objdump));
}
None
}

/// Builds a `std.sys.RawCommand` from UTF-8 `words` without invoking a shell.
pub(crate) fn raw_command_from_words(words: &[Str]) -> RawCommand {
let mut argv: Vec<Bytes> = Vec::with_capacity(words.len());
for w in words.iter() {
let mut one: Bytes = Bytes::with_capacity(w.len());
rt::push_bytes(&mut one, w.as_bytes());
argv.push(one);
}
rt::RawCommand::new(argv)
}

/// Returns `bin_path` prefixed with `./` when it starts with `-` (option flag) or `@`
/// (GNU/LLVM objdump response-file expansion, which applies even after `--`).
pub(crate) fn safe_objdump_input_path(bin_path: &str) -> Str {
if bin_path.starts_with("-") || bin_path.starts_with("@") {
rt::text(&[&"./", &bin_path])
} else {
rt::owned(&bin_path)
}
}

/// Disassembles `bin_path` with explicit AT&T syntax via direct argv, streaming stdout in bounded
/// chunks and failing on spawn, read, or non-zero exit status.
pub(crate) fn scan_binary_isa(tool_path: &str, tool_kind: ObjdumpKind, bin_path: &str) -> Result<IsaCounts, Str> {
if tool_path.is_empty() || bin_path.is_empty() {
return Err(Str::lit("--check-isa: empty disassembler or binary path"));
}
let tool_name: Str = basename_of(tool_path);
let safe_path: Str = safe_objdump_input_path(bin_path);
let words: Vec<Str> = match tool_kind {
ObjdumpKind::LlvmObjdump => vec![rt::owned(&tool_path), Str::lit("-d"), Str::lit("--no-show-raw-insn"), Str::lit("--x86-asm-syntax=att"), safe_path],
ObjdumpKind::Objdump => vec![rt::owned(&tool_path), Str::lit("-d"), Str::lit("--no-show-raw-insn"), Str::lit("-M"), Str::lit("att"), safe_path],
};
let cmd: RawCommand = raw_command_from_words(&words);
let spawn_opts: SpawnOptions = SpawnOptions { stdin: StdinMode::Null, stdout: Stream::Inherit, stderr: Stream::Null, own_group: false, reset_sigpipe: true, detached: false };
let mut child: ReadPipeChild = match rt::sys::spawn_stdout_raw(&cmd, &spawn_opts) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(rt::text(&[&"--check-isa: failed to run ", &tool_name, &" on '", &bin_path, &"': ", &kind])), };
let mut scanner: IsaScanner = isa_scanner_new();
let mut buf: Bytes = Bytes::with_capacity(65_536);
let mut read_err: Option<Str> = None;
loop {
buf.clear();
let got: Result<u64, Str> = match 'try_5: {
Ok(Ok(match child.read_some(&mut buf) { Ok(v) => v, Err(e) => break 'try_5 Err(e) }))
} { Ok(v) => v, Err(IoError { kind, .. }) => Err(rt::text(&[&kind])), };
match &got {
Err(msg) => {
read_err = Some(rt::owned(&msg));
break;
},
Ok(n) => {
if *n == 0 {
break;
}
isa_scanner_feed(&mut scanner, &buf);
},
}
}
if let Some(msg) = &read_err {
rt::ReadPipeChild::abort(child);
return Err(rt::text(&[&"--check-isa: failed reading ", &tool_name, &" output for '", &bin_path, &"': ", &msg]));
}
let exit: Exit = match rt::ReadPipeChild::close(child) { Ok(v) => v, Err(IoError { kind, .. }) => return Err(rt::text(&[&"--check-isa: failed waiting for ", &tool_name, &" on '", &bin_path, &"': ", &kind])), };
let code: i32 = exit_to_code(exit);
if code != 0 {
return Err(rt::text(&[&"--check-isa: ", &tool_name, &" exited with ", &fmt_exit_code(code), &" on '", &bin_path, &"'"]));
}
Ok(isa_scanner_finish(&mut scanner))
}

pub(crate) const MAX_ISA_DEPS: u64 = 64;

pub(crate) const MAX_LDD_OUTPUT_BYTES: u64 = 1_048_576;
