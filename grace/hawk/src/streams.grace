use std.str
use std.sys
use std.io
use syntax

pub fn stdin() -> str {
    var b = Bytes.with_capacity(4096)
    while !sys.stdin_eof() {
        let s = sys.read_stdin_bytes(1)
        if !sys.stdin_eof() { b.push(str.byte_at(s, 0)) }
    }
    syntax.encode(b)
}

// Only explicit AWK command operations enter this module's shell functions.
// Pass one raw command argument; quoting, expansions and redirects belong to sh.
fn shell(command: str) -> StrVec {
    let raw = syntax.decode(command)
    if raw.find_byte(0, 0) >= 0 {
        io.eprintln("hawk: NUL in command")
        sys.exit(2)
    }
    var args = StrVec.new()
    args.push("/bin/sh")
    args.push("-c")
    args.push(raw.to_str())
    args
}

fn exit_status(code: i64) -> i64 {
    // On Darwin std.sys encodes signal deaths as 128+signal. The original
    // wait status isn't exposed, so explicit high exits can be ambiguous.
    if code > 128 && code < 160 { return code + 128 }
    code
}

pub fn run_system(command: str) -> i64 {
    if command == "" { return 0 }
    exit_status(sys.exec_argv(shell(command)))
}

pub fn read_pipe(command: str, mut status: i64) -> str {
    status = exit_status(sys.exec_capture(shell(command)))
    io.eprint(sys.last_stderr())
    syntax.encode(Bytes.from_str(sys.last_stdout()))
}

// The VM coalesces writes until close or shutdown. Feed the entire stream to
// one child, not one process per print. Capture both channels to avoid blocking.
pub fn write_pipe(command: str, input: str, mut status: i64) -> str {
    let raw = syntax.decode(input)
    if raw.find_byte(0, 0) >= 0 {
        io.eprintln("hawk: NUL in command pipe input is not supported")
        sys.exit(2)
    }
    let data = raw.to_str()
    write_plain(command,data,mut status)
}

pub fn write_plain(command: str,input: str,mut status: i64) -> str {
    status = exit_status(sys.exec_capture_stdin(shell(command), input))
    io.eprint(sys.last_stderr())
    syntax.encode(Bytes.from_str(sys.last_stdout()))
}
