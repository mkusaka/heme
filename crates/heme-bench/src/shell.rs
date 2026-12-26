//! Command-line splitting, and the conservative guess at which program a shell command runs.
use crate::binary::basename;

/// Splits a command with POSIX quoting (`'..'`, `".."`, `\`) but no expansion.
pub fn split(raw: &str) -> Result<Vec<String>, String> {
    let (mut out, mut cur, mut in_tok, mut quote) = (vec![], String::new(), false, None);
    let mut it = raw.chars().peekable();
    while let Some(c) = it.next() {
        match (quote, c) {
            (None, ' ' | '\t' | '\n' | '\r') => {
                if std::mem::take(&mut in_tok) {
                    out.push(std::mem::take(&mut cur));
                }
                continue;
            }
            (None, '\'' | '"') => quote = Some(c),
            (None, '\\') => match it.next() {
                Some(n) => cur.push(n),
                None => return Err(format!("trailing backslash in command: {raw}")),
            },
            (Some(q), _) if q == c => quote = None,
            (Some('"'), '\\') if matches!(it.peek(), Some('"' | '\\' | '$' | '`')) => {
                cur.push(it.next().unwrap());
            }
            _ => cur.push(c),
        }
        in_tok = true;
    }
    if quote.is_some() {
        return Err(format!("unterminated quote in command: {raw}"));
    }
    if in_tok {
        out.push(cur);
    }
    if out.is_empty() {
        return Err("command cannot be empty".into());
    }
    Ok(out)
}

/// Whether the text uses shell operators, so a failed direct launch can suggest `--shell sh`.
pub fn has_operators(raw: &str) -> bool {
    let mut quote = None;
    let mut it = raw.chars().peekable();
    while let Some(c) = it.next() {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (None | Some('"'), '\\') => {
                it.next();
            }
            (None, '|' | ';' | '&' | '>' | '<' | '`') => return true,
            (None, '$') if it.peek() == Some(&'(') => return true,
            (Some(q), _) if q == c => quote = None,
            _ => {}
        }
    }
    false
}

pub fn is_known_shell(base: &str) -> bool {
    matches!(
        base,
        "sh" | "bash" | "zsh" | "dash" | "ksh" | "ash" | "mksh"
    ) || ["cmd", "cmd.exe"]
        .iter()
        .any(|n| base.eq_ignore_ascii_case(n))
}

/// Shells, keywords and wrappers that would run some other, unchecked program.
pub fn is_dispatcher(path: &str) -> bool {
    const SHELLS: &[&str] = &[
        "fish", "csh", "tcsh", "pdksh", "yash", "oksh", "busybox", "toybox", "rbash",
    ];
    const WINDOWS_SHELLS: &[&str] = &[
        "pwsh",
        "pwsh.exe",
        "powershell",
        "powershell.exe",
        "sh.exe",
        "bash.exe",
    ];
    const WRAPPERS: &[&str] = &[
        "!", ".", "source", "eval", "exec", "command", "builtin", "time", "nohup", "nice",
        "ionice", "timeout", "stdbuf", "taskset", "numactl", "setsid", "strace", "ltrace", "xargs",
        "sudo", "su", "doas", "chroot", "if", "for", "while", "until", "case", "then", "do",
        "function", "typeset", "declare", "local", "export", "unset", "alias", "unalias", "cd",
        "pushd", "popd", "set", "shopt", "trap", "coproc", "select", "env", "readonly",
    ];
    let base = basename(path);
    is_known_shell(base)
        || SHELLS.contains(&base)
        || WRAPPERS.contains(&base)
        || WINDOWS_SHELLS.iter().any(|n| base.eq_ignore_ascii_case(n))
}

/// Bare words a POSIX shell runs itself instead of looking them up on `PATH`.
pub const BUILTINS: &[&str] = &[
    ":",
    "[",
    "echo",
    "printf",
    "true",
    "false",
    "pwd",
    "test",
    "kill",
    "read",
    "wait",
    "umask",
    "ulimit",
    "getopts",
    "hash",
    "jobs",
    "fg",
    "bg",
    "disown",
    "times",
    "type",
    "which",
    "print",
    "let",
    "fc",
    "history",
    "help",
    "enable",
    "mapfile",
    "readarray",
    "compgen",
    "complete",
    "compopt",
    "bind",
    "caller",
    "dirs",
    "logout",
    "suspend",
    "emulate",
    "autoload",
    "unfunction",
    "rehash",
    "whence",
    "limit",
    "unlimit",
    "sched",
    "vared",
    "zmodload",
    "noglob",
    "nocorrect",
    "repeat",
    "foreach",
    "break",
    "continue",
    "exit",
    "return",
    "shift",
    "chdir",
    "elif",
    "else",
    "fi",
    "done",
    "esac",
    "in",
    "setopt",
    "unsetopt",
    "where",
    "unhash",
    "disable",
    "functions",
    "integer",
    "float",
    "bye",
    "stop",
    "newgrp",
];
const CMD_BUILTINS: &[&str] = &[
    "cls", "dir", "copy", "del", "erase", "move", "ren", "rename", "md", "mkdir", "rd", "rmdir",
    "ver", "vol", "path", "prompt", "title", "color", "assoc", "ftype", "mklink", "call", "goto",
    "start", "pause", "rem", "setlocal", "endlocal", "verify", "date", "time", "chdir", "pushd",
    "popd", "echo", "type", "set", "cd", "exit", "if", "for", "break", "shift", "else", "in", "do",
    "dpath", "keys",
];

/// The program of a plain single command: one unquoted word, then plain or quoted arguments and
/// simple redirections. Anything a shell could expand or chain answers `None`.
pub fn plain_program(expr: &str) -> Option<&str> {
    enum State {
        Command,
        Args,
        Target,
    }
    let b = expr.as_bytes();
    let blank = |c: u8| c == b' ' || c == b'\t';
    let (mut i, mut state, mut prog) = (0, State::Command, None);
    loop {
        while i < b.len() && blank(b[i]) {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let args = matches!(state, State::Args);
        if args {
            let n = match &b[i..] {
                [b'>', b'>', ..] | [b'1' | b'2', b'>', ..] => 2,
                [b'<' | b'>', ..] => 1,
                _ => 0,
            };
            if n > 0 {
                i += n;
                if i >= b.len() || matches!(b[i], b'<' | b'>' | b'&' | b'|' | b'(' | b')') {
                    return None;
                }
                state = State::Target;
                continue;
            }
        }
        let start = i;
        while i < b.len() && !blank(b[i]) {
            let c = b[i];
            if c == b'\'' || c == b'"' {
                let body = &b[i + 1..];
                let end = body.iter().position(|x| *x == c)?;
                let bad = |x: &u8| {
                    (*x < 0x20 && *x != b'\t') || (c == b'"' && matches!(x, b'$' | b'`' | b'\\'))
                };
                if !args || body[..end].iter().any(bad) {
                    return None;
                }
                i += end + 2;
                continue;
            }
            if c < 0x20 || b"\x7f&|;`$(){}\\*?[]~#<>".contains(&c) {
                return None;
            }
            if c == b'=' && matches!(state, State::Command) {
                return None;
            }
            i += 1;
        }
        if i == start {
            return None;
        }
        if matches!(state, State::Command) {
            let p = &expr[start..i];
            if is_dispatcher(p) || BUILTINS.contains(&p) {
                return None;
            }
            prog = Some(p);
        }
        state = State::Args;
    }
    if matches!(state, State::Target) {
        None
    } else {
        prog
    }
}

/// Whether `argv` runs a recognized shell with `-c`.
pub fn is_shell_call(argv: &[String]) -> bool {
    argv.len() >= 3 && argv[1] == "-c" && is_known_shell(basename(&argv[0]))
}

/// The word naming the benchmarked program, when it can be told without running a shell.
pub fn program_of(argv: &[String]) -> Option<&str> {
    if !is_shell_call(argv) {
        return argv.first().map(String::as_str);
    }
    let base = basename(&argv[0]);
    let is_cmd = base.eq_ignore_ascii_case("cmd") || base.eq_ignore_ascii_case("cmd.exe");
    if is_cmd && argv[2].contains(['%', '^', '!', '\'']) {
        return None;
    }
    let p = plain_program(&argv[2])?;
    let hidden = is_cmd && CMD_BUILTINS.iter().any(|n| p.eq_ignore_ascii_case(n));
    (!hidden).then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_like_a_posix_shell() {
        let ok = |s: &str| split(s).unwrap();
        assert_eq!(
            ok("a 'b c' \"d \\\" e\" f\\ g"),
            ["a", "b c", "d \" e", "f g"]
        );
        assert_eq!(ok("a '' b"), ["a", "", "b"]);
        assert_eq!(ok("a\"b\"'c'"), ["abc"]);
        assert_eq!(ok(r#""x\ny""#), [r"x\ny"]);
        assert_eq!(ok("日本 語"), ["日本", "語"]);
        assert!(split("a \\").unwrap_err().starts_with("trailing backslash"));
        assert!(split("a 'b").unwrap_err().starts_with("unterminated quote"));
        assert_eq!(split("  \n").unwrap_err(), "command cannot be empty");
    }

    #[test]
    fn operators_are_seen_only_outside_quotes() {
        assert!(has_operators("a | b") && has_operators("a $(b)") && has_operators("a > f"));
        assert!(!has_operators("a '|' \"> $(x)\" \\| $HOME"));
    }

    #[test]
    fn plain_commands_only() {
        for (e, want) in [
            ("./tool a 'b $c' \"d\" > out 2>err < in", Some("./tool")),
            ("rg -c x", Some("rg")),
            ("echo hi", None),
            ("/bin/echo hi", Some("/bin/echo")),
            ("FOO=1 tool", None),
            ("env tool", None),
            ("/usr/bin/env tool", None),
            ("bash x", None),
            ("tool; other", None),
            ("tool $x", None),
            ("tool \"$x\"", None),
            ("tool *.c", None),
            ("tool 2>&1", None),
            ("tool >", None),
            ("'tool' a", None),
            ("tool 'a", None),
            ("", None),
        ] {
            assert_eq!(plain_program(e), want, "{e}");
        }
    }

    #[test]
    fn shell_calls_are_unwrapped() {
        let argv = |s: &str, e: &str| [s.to_string(), "-c".into(), e.into()];
        assert_eq!(program_of(&argv("/bin/bash", "rg x")), Some("rg"));
        assert_eq!(program_of(&argv("cmd.exe", "dir x")), None);
        assert_eq!(program_of(&argv("fish", "rg x")), Some("fish"));
    }
}
