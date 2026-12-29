use std.str
use std.sys
use std.fs
use std.io
use types.{Config, Cmd, Pattern, bad, die, stdin, append, has, digit}
use parser
use vm

fn help() {
    io.print("usage: hsed [OPTION]... [SCRIPT] [FILE]...\nInterpret a script of editing commands for each FILE.\n\n  -n, --quiet, --silent           suppress automatic printing of pattern space\n  -e SCRIPT, --expression=SCRIPT  add SCRIPT to the program\n  -f FILE, --file=FILE            add the script read from FILE to the program\n  -E, -r, --regexp-extended       use extended regular expressions\n  -i[SUFFIX], --in-place[=SUFFIX]  edit files in place, backing up with SUFFIX\n  -s, --separate                  treat each FILE as a separate stream\n  -z, --null-data                 separate lines with NUL bytes\n  -u, --unbuffered                flush output after every line\n  -l N, --line-length=N           wrap the l command at N characters (default 70)\n      --posix                     disable GNU extensions\n      --help                      show this help and exit\n      --version                   show the version and exit\n\nIf no -e or -f is given, the first operand is the script. With no FILE, or\nwhen FILE is -, read standard input.\n")
}

fn path(s: str) -> str {
    if !str.is_valid_utf8(s) { bad("invalid UTF-8 byte sequence in argument") }
    s
}

fn count(s: str) -> i64 {
    var n = 0
    var lo = 0
    var hi = 0
    if str.len(s) == 0 { bad("invalid line-length argument: ''") }
    for i in 0..str.len(s) {
        let c = str.byte_at(s, i)
        if !digit(c) { bad("invalid line-length argument: '" + s + "'") }
        let x = lo*10 + c - 48
        lo = x & 4294967295
        hi = hi*10 + (x >> 32)
        if hi > 4294967295 { bad("line-length argument out of range: '" + s + "'") }
        n = if hi >= 2147483648 { 9223372036854775807 } else { (hi << 32) + lo }
    }
    n
}

fn longflag(k: str) -> i64 {
    if str.eq(k, "--expression") { return 101 }
    if str.eq(k, "--file") { return 102 }
    if str.eq(k, "--in-place") { return 105 }
    if str.eq(k, "--line-length") { return 108 }
    0
}

fn cli(mut cfg: Config, mut src: StrVec, mut kind: Bytes, mut files: StrVec) {
    var args = StrVec.new()
    var stop = false
    var i = 1
    while i < sys.argc() {
        let s = sys.arg(i)
        i += 1
        let n = str.len(s)
        if stop || n < 2 || str.byte_at(s, 0) != 45 {
            args.push(s)
            if sys.has_env("POSIXLY_CORRECT") { stop = true }
            continue
        }
        if str.eq(s, "--") {
            stop = true
            continue
        }
        if str.eq(s, "--help") {
            help()
            sys.exit(0)
        }
        if str.eq(s, "--version") {
            println("hsed 0.1.0")
            sys.exit(0)
        }
        if str.eq(s, "--quiet") || str.eq(s, "--silent") {
            cfg.quiet = 1
            continue
        }
        if str.eq(s, "--regexp-extended") {
            cfg.ere = 1
            continue
        }
        if str.eq(s, "--separate") {
            cfg.separate = 1
            continue
        }
        if str.eq(s, "--null-data") {
            cfg.sep = 0
            continue
        }
        if str.eq(s, "--unbuffered") {
            cfg.unbuf = 1
            continue
        }
        if str.eq(s, "--posix") {
            cfg.posix = 1
            continue
        }
        var j = 1
        while j < n {
            var c = str.byte_at(s, j)
            j += 1
            var attached = j < n
            if c == 45 && j == 2 {
                var k = str.find(s, "=")
                attached = k >= 0
                if k < 0 { k = n }
                j = k + 1
                c = longflag(str.slice(s, 0, k))
                if c == 0 { bad("unrecognized option '" + s + "'") }
            }
            if c == 'n' { cfg.quiet = 1 } else if c == 's' { cfg.separate = 1 } else if c == 'z' { cfg.sep = 0 }
            else if c == 'u' { cfg.unbuf = 1 } else if c == 'E' || c == 'r' { cfg.ere = 1 }
            else if has("efil", c) {
                var v = ""
                if attached { v = str.slice(s, j, n) } else if c != 105 {
                    if i == sys.argc() {
                        if str.starts_with(s, "--") { bad("option '" + s + "' requires an argument") }
                        bad("option requires an argument -- '" + str.slice(s, j - 1, j) + "'")
                    }
                    v = sys.arg(i)
                    i += 1
                }
                if c == 'i' {
                    cfg.edit = 1
                    cfg.separate = 1
                    cfg.suffix = path(v)
                }
                else if c == 'l' { cfg.width = count(v) }
                else {
                    if c == 102 { path(v) }
                    src.push(v)
                    kind.push(c)
                }
                break
            } else {
                let ch = if c >= 128 { "�" } else { str.slice(s, j - 1, j) }
                bad("invalid option -- '" + ch + "'")
            }
        }
    }
    var start = 0
    if src.len() == 0 {
        if args.len() == 0 { bad("no script specified") }
        src.push(args.get(0))
        kind.push(101)
        start = 1
    }
    for k in start..args.len() { files.push(path(args.get(k))) }
    if files.len() == 0 {
        if cfg.edit != 0 { bad("no input files") }
        files.push("-")
    }
    if cfg.edit != 0 {
        for k in 0..files.len() {
            if str.eq(files.get(k), "-") { bad("cannot use -i with standard input") }
        }
    }
}

fn script(path: str) -> Bytes with fs.Read {
    if str.eq(path, "-") { return stdin() }
    if fs.is_dir(path) { die("couldn't open file " + path + ": Is a directory", 4) }
    if !fs.exists(path) { die("couldn't open file " + path + ": No such file or directory", 4) }
    fs.read_bytes(path)
}

fn load(src: StrVec, kind: Bytes, mut s: Bytes, mut br: Bytes) with fs.Read {
    for i in 0..src.len() {
        let v = src.get(i)
        let start = s.len()
        if kind[i] == 101 { s.push_str(v) } else {
            let data = script(v)
            append(mut s, data, 0, data.len())
        }
        while br.len() < s.len() { br.push(0) }
        if i + 1 < src.len() && (kind[i] == 101 || s.len() > start) {
            if kind[i] == 102 && s[s.len() - 1] == 10 { br[s.len() - 1] = 2 } else {
                br.push(1)
                s.push(10)
            }
        }
    }
}

fn main() -> i64 {
    var cfg = Config { quiet: 0, ere: 0, posix: 0, sep: 10, width: 70, separate: 0, edit: 0, suffix: "", unbuf: 0 }
    if sys.has_env("POSIXLY_CORRECT") { cfg.posix = 1 }
    var src = StrVec.new()
    var kind = Bytes.new()
    var files = StrVec.new()
    cli(mut cfg, mut src, mut kind, mut files)
    var s = Bytes.new()
    var br = Bytes.new()
    load(src, kind, mut s, mut br)
    var table: Vec[Pattern] = Vec.new()
    var names = StrVec.new()
    var code: Vec[Cmd] = Vec.new()
    parser.parse_program(s, br, mut cfg, mut table, mut names, mut code)
    vm.run(cfg, code, table, names, files)
}
