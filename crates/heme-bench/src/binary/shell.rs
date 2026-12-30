//! `apps/bbench/binary/shell.blood`.
use crate::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum ShellScanState {
CmdWord,
ArgOrRedir,
RedirTarget,
}

/// Whether `b` is a shell operator, expansion, escape, glob, comment, or control byte disallowed
/// outside quotes by [[first_shell_program]].
pub(crate) fn is_shell_forbidden_byte(b: u8) -> bool {
b < 0x20 || b == 0x7f || b == b'&' || b == b'|' || b == b';' || b == b'`' || b == b'$' || b == b'(' || b == b')' || b == b'{' || b == b'}' || b == b'\\' || b == b'*' || b == b'?' || b == b'[' || b == b']' || b == b'~' || b == b'#'
}

/// Whether `base` is a recognized outer `-c` shell basename whose inner command line can be
/// inspected by [[first_shell_program]].
pub(crate) fn is_known_shell_name(base: &str) -> bool {
base == "sh" || base == "bash" || base == "zsh" || base == "dash" || base == "ksh" || base == "ash" || base == "mksh" || base.eq_ignore_ascii_case("cmd") || base.eq_ignore_ascii_case("cmd.exe")
}

pub(crate) fn eq_any_ascii_ci(name: &str, list: &[Str]) -> bool {
for i in 0u64..list.len() as u64 {
if name.eq_ignore_ascii_case(&list[i as usize]) {
return true;
}
}
false
}

pub(crate) const NESTED_SHELLS_CI: [&str; 6] = ["pwsh", "pwsh.exe", "powershell", "powershell.exe", "sh.exe", "bash.exe"];

/// Whether `base` is a shell executable that can dispatch an unchecked inner command.
pub(crate) fn is_nested_shell_name(base: &str) -> bool {
is_known_shell_name(base) || base == "fish" || base == "csh" || base == "tcsh" || base == "pdksh" || base == "yash" || base == "oksh" || base == "busybox" || base == "toybox" || base == "rbash" || eq_any_ascii_ci(base, &NESTED_SHELLS_CI.map(Str::from))
}

/// Whether `tok` is a shell keyword, builtin, or wrapper command that delegates execution to a
/// later word or alters the lookup environment.
pub(crate) fn is_shell_wrapper_or_keyword(tok: &str) -> bool {
let base: Str = basename_of(tok);
base == "!" || base == "." || base == "source" || base == "eval" || base == "exec" || base == "command" || base == "builtin" || base == "time" || base == "nohup" || base == "nice" || base == "ionice" || base == "timeout" || base == "stdbuf" || base == "taskset" || base == "numactl" || base == "setsid" || base == "strace" || base == "ltrace" || base == "xargs" || base == "sudo" || base == "su" || base == "doas" || base == "chroot" || base == "if" || base == "for" || base == "while" || base == "until" || base == "case" || base == "then" || base == "do" || base == "function" || base == "typeset" || base == "declare" || base == "local" || base == "export" || base == "unset" || base == "alias" || base == "unalias" || base == "cd" || base == "pushd" || base == "popd" || base == "set" || base == "shopt" || base == "trap" || base == "coproc" || base == "select" || base == "env" || base == "readonly"
}

/// Whether `name` is on the list of common POSIX/bash/zsh/dash builtins that execute inline or
/// shadow an external `PATH` binary when invoked as a bare word (no `/` or `\`) under `--shell`.
/// Keywords and wrapper builtins already in [[is_shell_wrapper_or_keyword]] are not repeated here.
pub(crate) fn is_shell_bare_builtin(name: &str) -> bool {
name == ":" || name == "[" || name == "echo" || name == "printf" || name == "true" || name == "false" || name == "pwd" || name == "test" || name == "kill" || name == "read" || name == "wait" || name == "umask" || name == "ulimit" || name == "getopts" || name == "hash" || name == "jobs" || name == "fg" || name == "bg" || name == "disown" || name == "times" || name == "type" || name == "which" || name == "print" || name == "let" || name == "fc" || name == "history" || name == "help" || name == "enable" || name == "mapfile" || name == "readarray" || name == "compgen" || name == "complete" || name == "compopt" || name == "bind" || name == "caller" || name == "dirs" || name == "logout" || name == "suspend" || name == "emulate" || name == "autoload" || name == "unfunction" || name == "rehash" || name == "whence" || name == "limit" || name == "unlimit" || name == "sched" || name == "vared" || name == "zmodload" || name == "noglob" || name == "nocorrect" || name == "repeat" || name == "foreach" || name == "break" || name == "continue" || name == "exit" || name == "return" || name == "shift" || name == "chdir" || name == "elif" || name == "else" || name == "fi" || name == "done" || name == "esac" || name == "in" || name == "setopt" || name == "unsetopt" || name == "where" || name == "unhash" || name == "disable" || name == "functions" || name == "integer" || name == "float" || name == "bye" || name == "stop" || name == "newgrp"
}

pub(crate) const CMD_BARE_BUILTINS: [&str; 48] = ["cls", "dir", "copy", "del", "erase", "move", "ren", "rename", "md", "mkdir", "rd", "rmdir", "ver", "vol", "path", "prompt", "title", "color", "assoc", "ftype", "mklink", "call", "goto", "start", "pause", "rem", "setlocal", "endlocal", "verify", "date", "time", "chdir", "pushd", "popd", "echo", "type", "set", "cd", "exit", "if", "for", "break", "shift", "else", "in", "do", "dpath", "keys"];

/// Whether `name` is on the list of common `cmd.exe` builtins (matched case-insensitively) when
/// invoked as a bare word under `--shell cmd` or `--shell cmd.exe`.
pub(crate) fn is_cmd_bare_builtin(name: &str) -> bool {
eq_any_ascii_ci(name, &CMD_BARE_BUILTINS.map(Str::from))
}

/// Whether `tok` carries neither `/` nor `\`, so a shell can dispatch it as a builtin before
/// consulting `PATH`.
pub(crate) fn is_bare_command_name(tok: &str) -> bool {
!tok.contains("/") && !tok.contains("\\")
}

/// Whether a `--shell` command token or canonicalized target path names a listed nested shell,
/// keyword, or wrapper dispatcher that can invoke an unchecked inner binary.
pub(crate) fn is_disallowed_shell_target(path_or_tok: &str) -> bool {
is_nested_shell_name(&basename_of(path_or_tok)) || is_shell_wrapper_or_keyword(path_or_tok)
}

/// Whether `spec.argv` invokes a recognized outer shell via `-c <expr>`.
pub(crate) fn is_shell_invoked_spec(spec: &CommandSpec) -> bool {
spec.argv.len() >= 3 && spec.argv[1] == "-c" && is_known_shell_name(&basename_of(&spec.argv[0]))
}

/// Strict allowlist for `--shell` ISA inference: accepts only a plain single command whose first
/// token is unquoted, contains no `=`, is neither a listed nested shell nor a wrapper/keyword, and
/// (when bare, with no `/` or `\`) is not a listed common POSIX/bash/zsh/dash builtin, followed by
/// plain or quoted arguments (rejecting `$`/`` ` ``/`\` inside double quotes, all control/newline
/// bytes, and all unquoted shell metacharacters) and optional `<`, `>`, `>>`, `1>`, or `2>` file
/// redirections targeting a plain unquoted word.
pub(crate) fn first_shell_program(expr: &str) -> Option<Str> {
let n: u64 = expr.len() as u64;
let mut i: u64 = 0;
let mut state: ShellScanState = ShellScanState::CmdWord;
let mut prog: Str = Str::new();
while i < n {
while i < n && (expr.as_bytes()[i as usize] == b' ' || expr.as_bytes()[i as usize] == b'\t') {
i += 1;
}
if i >= n {
break;
}
let b0: u8 = expr.as_bytes()[i as usize];
if matches!(state, ShellScanState::ArgOrRedir) {
let redir_len: u64 = if b0 == b'<' {
1
} else if b0 == b'>' {
if i + 1 < n && expr.as_bytes()[(i + 1) as usize] == b'>' {
2
} else {
1
}
} else if (b0 == b'1' || b0 == b'2') && i + 1 < n && expr.as_bytes()[(i + 1) as usize] == b'>' {
2
} else {
0
};
if redir_len > 0 {
i += redir_len;
if i >= n {
return None;
}
let nxt: u8 = expr.as_bytes()[i as usize];
if nxt == b'<' || nxt == b'>' || nxt == b'&' || nxt == b'|' || nxt == b'(' || nxt == b')' {
return None;
}
state = ShellScanState::RedirTarget;
continue;
}
}
let start: u64 = i;
let allow_quotes: bool = matches!(state, ShellScanState::ArgOrRedir);
let forbid_eq: bool = matches!(state, ShellScanState::CmdWord);
while i < n {
let b: u8 = expr.as_bytes()[i as usize];
if b == b' ' || b == b'\t' {
break;
}
if b == b'\'' || b == b'"' {
if !allow_quotes {
return None;
}
i += 1;
while i < n && expr.as_bytes()[i as usize] != b {
let qb: u8 = expr.as_bytes()[i as usize];
if (qb < 0x20 && qb != b'\t') || (b == b'"' && (qb == b'$' || qb == b'`' || qb == b'\\')) {
return None;
}
i += 1;
}
if i >= n {
return None;
}
i += 1;
continue;
}
if is_shell_forbidden_byte(b) || b == b'<' || b == b'>' || (forbid_eq && b == b'=') {
return None;
}
i += 1;
}
if i == start {
return None;
}
match state {
ShellScanState::CmdWord => {
prog = Str::from(&expr[start as usize..i as usize]);
if is_disallowed_shell_target(&prog) || (is_bare_command_name(&prog) && is_shell_bare_builtin(&prog)) {
return None;
}
state = ShellScanState::ArgOrRedir;
},
ShellScanState::RedirTarget => {
state = ShellScanState::ArgOrRedir;
},
ShellScanState::ArgOrRedir => {},
}
}
if !matches!(state, ShellScanState::ArgOrRedir) || prog.is_empty() {
return None;
}
Some(prog)
}

pub(crate) fn candidate_program_token(spec: &CommandSpec) -> Option<Str> {
if spec.argv.is_empty() {
return None;
}
if is_shell_invoked_spec(spec) {
let base: Str = basename_of(&spec.argv[0]);
let expr = &spec.argv[2];
let is_cmd: bool = base.eq_ignore_ascii_case("cmd") || base.eq_ignore_ascii_case("cmd.exe");
if is_cmd && (expr.contains("%") || expr.contains("^") || expr.contains("!") || expr.contains("'")) {
return None;
}
let Some(prog) = first_shell_program(expr) else {
return None;
};
if is_cmd && is_bare_command_name(&prog) && is_cmd_bare_builtin(&prog) {
return None;
}
return Some(prog);
}
Some(spec.argv[0].clone())
}
