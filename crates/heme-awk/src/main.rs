//! `apps/bawk2/main.blood`.
use crate::*;

pub const VERSION_TRIPLE: &str = env!("CARGO_PKG_VERSION");

pub const VERSION: &str = concat!("hawk ", env!("CARGO_PKG_VERSION"));

pub(crate) const CLI_HELP: &str = "usage: hawk [-F fs] [-v var=value] [-f progfile | -e prog | 'prog'] [--posix] [-safe] [--version] [file ...]\n";

#[derive(Debug)]
pub(crate) enum CliPreOp {
SetFs(Bytes),
SetVar { name: Bytes, val: Bytes },
}

#[derive(Debug)]
pub(crate) enum CliProgPart {
File(OsPath),
Inline(Bytes),
}

#[derive(Debug)]
pub(crate) struct CliProgSpan {
pub name: Str,
pub start_line: u32,
pub end_line: u32,
}

#[derive(Debug)]
pub(crate) enum CliParsed {
Help,
Version,
Run { pre_ops: Vec<CliPreOp>, prog_parts: Vec<CliProgPart>, operands: Vec<Bytes>, posix_mode: bool, safe_mode: bool },
}

pub(crate) fn cli_bytes_copy(src: &[u8]) -> Bytes {
let mut b: Bytes = Bytes::with_capacity(src.len());
if !src.is_empty() {
rt::push_bytes(&mut b, src);
}
b
}

pub(crate) fn cli_random_sip_key() -> Option<SipKey> {
match 'try_1: {
Ok(Some(match rt::SipKey::random() { Ok(v) => v, Err(e) => break 'try_1 Err(e) }))
} { Ok(v) => v, Err(Errno { code }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: failed to read OS entropy (errno ", &code, &")"]));
None
}, }
}

pub(crate) fn cli_eprint_err(msg: &str, safe: bool) {
if safe && !msg.starts_with("safe mode:") {
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: safe mode: ", &msg]));
} else {
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: ", &msg]));
}
}

pub(crate) fn cli_write_stdout(text: &str) -> u8 {
match 'try_2: {
let _ = match rt::sys::stdio::write_out_or_broken_pipe(text.as_bytes()) { Ok(v) => v, Err(e) => break 'try_2 Err(e) };
Ok(0)
} { Ok(v) => v, Err(IoError { .. }) => {
rt::sys::stdio::eprintln("hawk: error writing standard output");
2
}, }
}

pub(crate) fn cli_count_newlines(bytes: &[u8]) -> u32 {
let mut cnt: u32 = 0;
let mut at: u64 = 0;
while at < bytes.len() as u64 {
let hit: u64 = rt::bytes::find_byte(bytes, at, bytes.len() as u64, b'\n');
if hit >= bytes.len() as u64 {
break;
}
cnt += 1;
at = hit + 1;
}
cnt
}

pub(crate) fn cli_parse_args(raw_args: &Vec<Bytes>, env_posix: bool) -> Result<CliParsed, CliFault> {
if raw_args.is_empty() {
return Err(CliFault { msg: Str::lit("missing program") });
}
let mut pre_raw: Vec<CliPreOp> = Vec::new();
let mut prog_parts: Vec<CliProgPart> = Vec::new();
let mut pos_args: Vec<Bytes> = Vec::new();
let mut posix_mode: bool = env_posix;
let mut safe_mode: bool = false;
let mut end_opts: bool = false;
let mut i: u64 = 0;
while i < raw_args.len() as u64 {
let arg = &raw_args[i as usize];
if end_opts || arg.len() <= 1 || arg[0] != b'-' {
pos_args.push(cli_bytes_copy(arg));
end_opts = true;
i += 1;
continue;
}
if rt::bytes::eq(arg, b"--") {
end_opts = true;
i += 1;
continue;
}
if rt::bytes::eq(arg, b"-h") || rt::bytes::eq(arg, b"--help") {
return Ok(CliParsed::Help);
}
if rt::bytes::eq(arg, b"-V") || rt::bytes::eq(arg, b"--version") || rt::bytes::eq(arg, b"-version") {
return Ok(CliParsed::Version);
}
if rt::bytes::eq(arg, b"--posix") {
posix_mode = true;
i += 1;
continue;
}
if rt::bytes::eq(arg, b"-safe") || rt::bytes::eq(arg, b"--safe") || rt::bytes::eq(arg, b"--sandbox") {
safe_mode = true;
i += 1;
continue;
}
let flag_ch: u8 = arg[1];
if flag_ch == b'F' {
let val: Bytes = if arg.len() > 2 {
cli_bytes_copy(&arg[2..arg.len()])
} else {
i += 1;
if i >= raw_args.len() as u64 {
return Err(CliFault { msg: Str::lit("no field separator") });
}
cli_bytes_copy(&raw_args[i as usize])
};
pre_raw.push(CliPreOp::SetFs(val));
i += 1;
continue;
}
if flag_ch == b'v' {
let spec: Bytes = if arg.len() > 2 {
cli_bytes_copy(&arg[2..arg.len()])
} else {
i += 1;
if i >= raw_args.len() as u64 {
return Err(CliFault { msg: Str::lit("no variable argument to -v") });
}
cli_bytes_copy(&raw_args[i as usize])
};
let sv = &spec[..];
let eq: u64 = rt::bytes::find_byte(sv, 0, sv.len() as u64, b'=');
if eq == 0 || eq >= sv.len() as u64 || !is_valid_awk_varname(&sv[..eq as usize]) {
let shown: Str = rt::OsPath::from_bytes(sv).display_safe();
return Err(CliFault { msg: rt::text(&[&"invalid -v option argument: ", &shown]) });
}
pre_raw.push(CliPreOp::SetVar { name: cli_bytes_copy(&sv[..eq as usize]), val: cli_bytes_copy(&sv[(eq + 1) as usize..sv.len()]) });
i += 1;
continue;
}
if flag_ch == b'f' {
let pbytes: Bytes = if arg.len() > 2 {
cli_bytes_copy(&arg[2..arg.len()])
} else {
i += 1;
if i >= raw_args.len() as u64 {
return Err(CliFault { msg: Str::lit("no program filename") });
}
cli_bytes_copy(&raw_args[i as usize])
};
prog_parts.push(CliProgPart::File(rt::OsPath::from_bytes(&pbytes)));
i += 1;
continue;
}
if flag_ch == b'e' {
let ebytes: Bytes = if arg.len() > 2 {
cli_bytes_copy(&arg[2..arg.len()])
} else {
i += 1;
if i >= raw_args.len() as u64 {
return Err(CliFault { msg: Str::lit("no program text after -e") });
}
cli_bytes_copy(&raw_args[i as usize])
};
prog_parts.push(CliProgPart::Inline(ebytes));
i += 1;
continue;
}
let bad: Str = rt::OsPath::from_bytes(arg).display_safe();
return Err(CliFault { msg: rt::text(&[&"unknown option ", &bad]) });
}
let mut pre_ops: Vec<CliPreOp> = Vec::with_capacity(pre_raw.len());
for op in pre_raw {
match op {
CliPreOp::SetFs(raw_fs) => {
if !posix_mode && rt::bytes::eq(&raw_fs, b"t") {
let mut tb: Bytes = Bytes::with_capacity(1);
rt::push_byte(&mut tb, b'\t');
pre_ops.push(CliPreOp::SetFs(tb));
} else {
pre_ops.push(CliPreOp::SetFs(unescape_awk_bytes(&raw_fs, true)));
}
},
CliPreOp::SetVar { name, val } => {
pre_ops.push(CliPreOp::SetVar { name, val });
},
}
}
if prog_parts.is_empty() {
if pos_args.is_empty() {
return Err(CliFault { msg: Str::lit("missing program") });
}
prog_parts.push(CliProgPart::Inline(cli_bytes_copy(&pos_args[0])));
let mut rem: Vec<Bytes> = Vec::with_capacity(pos_args.len() - 1);
for k in 1..pos_args.len() as u64 {
rem.push(cli_bytes_copy(&pos_args[k as usize]));
}
return Ok(CliParsed::Run { pre_ops, prog_parts, operands: rem, posix_mode, safe_mode });
}
Ok(CliParsed::Run { pre_ops, prog_parts, operands: pos_args, posix_mode, safe_mode })
}

pub(crate) fn cli_format_line_loc(spans: &Vec<CliProgSpan>, line: u32) -> Str {
if !spans.is_empty() {
let last = &spans[spans.len() - 1];
let mut fname: Str = last.name.clone();
let mut local_line: u32 = if line >= last.start_line {
(line - last.start_line) + 1
} else {
line
};
for i in 0..spans.len() as u64 {
if line >= spans[i as usize].start_line && line < spans[i as usize].end_line {
fname = spans[i as usize].name.clone();
local_line = (line - spans[i as usize].start_line) + 1;
break;
}
}
return rt::text(&[&"at source line ", &local_line, &" source file ", &fname]);
}
rt::text(&[&"at source line ", &line])
}

/// Primary seeded entrypoint called by `main()` with `std.crypto.SipKey.random()`.
pub fn exec_raw_args_seeded(prog_name: &[u8], raw_args: &Vec<Bytes>, key: SipKey) -> u8 {
exec_raw_args_mode(prog_name, raw_args, key, false)
}

/// Runs `bawk` with safe-mode execution enforced regardless of caller flags and a caller-supplied
/// `SipKey` (for sandboxed or freestanding hosts such as `bsh` that cannot import
/// `std.sys.Random`), while still reading `-f` program files through the caller's `std.sys.Fs`
/// layer (for hosts that confine `Fs` to a VFS). An explicit `-safe`, `--safe`, or `--sandbox`
/// flag in `raw_args` still rejects `-f` program files (except `-` and, outside `--posix`,
/// `/dev/stdin`, which read from stdin rather than opening a file).
pub fn exec_raw_args_sandboxed(prog_name: &[u8], raw_args: &Vec<Bytes>, key: SipKey) -> u8 {
exec_raw_args_mode(prog_name, raw_args, key, true)
}

pub(crate) fn exec_raw_args_mode(prog_name: &[u8], raw_args: &Vec<Bytes>, key: SipKey, force_safe: bool) -> u8 {
let env_posix: bool = matches!(rt::sys::env::var("POSIXLY_CORRECT"), Some(_));
let parsed: CliParsed = match cli_parse_args(raw_args, env_posix) { Ok(v) => v, Err(CliFault { msg }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: ", &msg]));
return 2;
}, };
match parsed {
CliParsed::Help => cli_write_stdout(CLI_HELP),
CliParsed::Version => cli_write_stdout(&rt::text(&[&VERSION, &"\n"])),
CliParsed::Run { pre_ops, prog_parts, operands, posix_mode, safe_mode } => {
let effective_safe: bool = safe_mode || force_safe;
let mut src_bytes: Bytes = Bytes::new();
let mut spans: Vec<CliProgSpan> = Vec::new();
let mut cur_line: u32 = 1;
let track_spans: bool = prog_parts.len() > 1 || (prog_parts.len() == 1 && matches!(prog_parts[0], CliProgPart::File(..)));
for i in 0..prog_parts.len() as u64 {
let before_len: u64 = src_bytes.len() as u64;
let label: Str = match &prog_parts[i as usize] {
CliProgPart::Inline(code) => {
if !code.is_empty() {
rt::push_bytes(&mut src_bytes, code);
}
Str::lit("<command-line>")
},
CliProgPart::File(path) => {
let shown: Str = path.display_safe();
if path.is_dash() || (!posix_mode && path.eq_bytes(b"/dev/stdin")) {
let stdin_b: Bytes = match rt::sys::stdio::read_all_bytes(u64::MAX) { Ok(v) => v, Err(IoError { .. }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: can't open file ", &shown]));
return 2;
}, };
if !stdin_b.is_empty() {
rt::push_bytes(&mut src_bytes, &stdin_b);
}
} else if safe_mode {
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: safe mode: -f ", &shown, &" is disabled"]));
return 2;
} else {
match rt::sys::fs::read_into_os(path, &mut src_bytes) { Ok(()) => {}, Err(IoError { .. }) => {
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: can't open file ", &shown]));
return 2;
}, };
}
shown
},
};
if track_spans {
let nls: u32 = cli_count_newlines(&src_bytes[before_len as usize..]);
if i + 1 < prog_parts.len() as u64 {
rt::push_byte(&mut src_bytes, b'\n');
}
let end_line: u32 = cur_line + nls + 1;
spans.push(CliProgSpan { name: label, start_line: cur_line, end_line });
cur_line = end_line;
}
}
let enc: Encoding = detect_encoding(posix_mode);
let ast: ProgramAst = match parse_program_safe(src_bytes, posix_mode, enc, effective_safe) { Ok(v) => v, Err(ParseError { line, msg, safe }) => {
if safe {
cli_eprint_err(&msg, true);
} else if line > 0 {
let loc: Str = cli_format_line_loc(&spans, line);
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: syntax error ", &loc, &": ", &msg]));
} else {
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: syntax error: ", &msg]));
}
return 2;
}, };
let mut cli_vars: Vec<Str> = Vec::new();
for i in 0..pre_ops.len() as u64 {
if let CliPreOp::SetVar { name, .. } = &pre_ops[i as usize] {
cli_vars.push(rt::text::from_utf8_lossy(name));
}
}
for i in 0..operands.len() as u64 {
let opb = &operands[i as usize];
let eq: u64 = rt::bytes::find_byte(opb, 0, opb.len() as u64, b'=');
if eq > 0 && eq < opb.len() as u64 && is_valid_awk_varname(&opb[..eq as usize]) {
cli_vars.push(rt::text::from_utf8_lossy(&opb[..eq as usize]));
}
}
let mut re_cache: RegexCache = RegexCache::new();
let compiled: CompiledProg = match compile_and_optimize(ast, &mut re_cache, &CompileOpts { safe_mode: effective_safe, posix_mode, enc, cli_vars }) { Ok(v) => v, Err(CompileError { line, msg, safe }) => {
if safe {
cli_eprint_err(&msg, true);
} else if line > 0 {
let loc: Str = cli_format_line_loc(&spans, line);
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: ", &msg, &" ", &loc]));
} else {
rt::sys::stdio::eprintln(&rt::text(&[&"hawk: ", &msg]));
}
return 2;
}, };
let mut vm: Vm = Vm::new(compiled, re_cache, enc, posix_mode, effective_safe, key);
let res: Result<u8, RuntimeError> = match 'try_11: {
match vm.init_cli_args(prog_name, operands) { Ok(v) => v, Err(e) => break 'try_11 Err(e) };
for i in 0..pre_ops.len() as u64 {
match &pre_ops[i as usize] {
CliPreOp::SetFs(val) => vm.set_fs(val),
CliPreOp::SetVar { name, val } => match vm.assign_named_var(name, val) { Ok(v) => v, Err(e) => break 'try_11 Err(e) },
}
}
Ok(Ok(match vm.run() { Ok(v) => v, Err(e) => break 'try_11 Err(e) }))
} { Ok(v) => v, Err(e) => Err(e), };
vm.close();
match res {
Ok(code) => code,
Err(RuntimeError { msg, safe }) => {
cli_eprint_err(&msg, safe);
2
},
}
},
}
}

/// Runs `bawk` with a fresh `SipKey` drawn from `std.sys.Random` (fails closed with exit 2 if
/// entropy cannot be read).
pub fn exec_raw_args(prog_name: &[u8], raw_args: &Vec<Bytes>) -> u8 {
match cli_random_sip_key() {
Some(key) => exec_raw_args_seeded(prog_name, raw_args, key),
None => 2,
}
}

pub fn program_argv0() -> Bytes {
match rt::os::argv0_bytes() {
Some(value) => value,
None => {
let mut b: Bytes = Bytes::with_capacity(4);
rt::push_bytes(&mut b, "hawk".as_bytes());
b
},
}
}

pub fn main() -> u8 {
{
match cli_random_sip_key() {
Some(key) => {
let argv0: Bytes = program_argv0();
exec_raw_args_seeded(&argv0, &rt::os::args_bytes(), key)
},
None => 2,
}
}
}
