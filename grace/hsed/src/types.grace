use std.io
use std.sys
use std.str

pub struct Config { pub quiet: i64, pub ere: i64, pub posix: i64, pub sep: i64, pub width: i64, pub separate: i64, pub edit: i64, pub suffix: str, pub unbuf: i64 }

// Scratch belongs to the compiled expression, not a match or record.
pub struct Pattern {
    pub code: Vec[i64], pub cache: Vec[i64], pub cap: Vec[i64],
    pub marks: Vec[i64], pub queue: Vec[i64], pub next: Vec[i64]
}

// kind: 0 any, 1 numeric, 2 last, 3 step, 4 regex, 5 relative, 6 multiple
pub struct Addr { pub kind: i64, pub n: i64, pub step: i64 }

pub struct Cmd {
    pub op: i64, pub a: Addr, pub b: Addr, pub neg: i64, pub target: i64,
    pub re: i64, pub parts: Vec[i64], pub nth: i64, pub global: i64, pub print: i64, pub group: i64,
    pub text: Bytes, pub file: i64, pub name: str
}

pub fn die(msg: str, code: i64) {
    io.eprintln("hsed: " + msg)
    sys.exit(code)
}

pub fn bad(msg: str) { die(msg, 2) }

pub fn at(s: Bytes, i: i64) -> i64 {
    if i >= 0 && i < s.len() { s[i] } else { -1 }
}

pub fn digit(c: i64) -> bool { c >= 48 && c <= 57 }

pub fn upper(c: i64) -> i64 {
    if c >= 97 && c <= 122 { c - 32 } else { c }
}

pub fn has(s: str, c: i64) -> bool {
    for i in 0..str.len(s) {
        if str.byte_at(s, i) == c { return true }
    }
    false
}

pub fn append(mut d: Bytes, s: Bytes, a: i64, b: i64) {
    if b <= a { return }
    let p = d.len()
    d.reserve(b - a)
    d.set_len(p + b - a)
    d.copy_from(p, s, a, b - a)
}

pub fn assign(mut d: Bytes, s: Bytes, a: i64, b: i64) {
    d.set_len(0)
    append(mut d, s, a, b)
}

pub fn find(s: Bytes, c: i64, start: i64) -> i64 {
    let p = s.find_byte(c, start)
    if p < 0 { s.len() } else { p }
}

pub fn stdin() -> Bytes {
    var d = Bytes.with_capacity(4096)
    while !sys.stdin_eof() {
        let s = sys.read_stdin_bytes(1)
        if !sys.stdin_eof() { d.push(str.byte_at(s, 0)) }
    }
    d
}
