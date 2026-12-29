use std.str
use std.sys
use std.fs
use parser
use syntax
use vm

fn display(s: str) -> str {
    if str.is_valid_utf8(s) {
        return s
    }
    var b = Bytes.new()
    let hex = "0123456789abcdef"
    for i in 0..str.len(s) {
        let c = str.byte_at(s, i)
        if c >= 128 {
            b.push_str("\\x")
            b.push(str.byte_at(hex, c / 16))
            b.push(str.byte_at(hex, c % 16))
        } else {
            b.push(c)
        }
    }
    b.to_str()
}

fn error(s: str) -> i64 {
    eprintln("hawk: " + s)
    2
}

fn main() -> i64 with fs.Read + fs.Write {
    var pre = StrVec.new()
    var parts = StrVec.new()
    var files = StrVec.new()
    var posix = sys.has_env("POSIXLY_CORRECT")
    var safe = false
    var i = 1
    while i < sys.argc() {
        let arg = sys.arg(i)
        let n = str.len(arg)
        if n <= 1 || str.byte_at(arg, 0) != 45 {
            break
        }
        i += 1
        if arg == "--" {
            break
        }
        if arg == "-h" || arg == "--help" {
            println("usage: hawk [-F fs] [-v var=value] [-f progfile | -e prog | 'prog'] [--posix] [-safe] [--version] [file ...]")
            return 0
        }
        if syntax.member(arg, "--version -version -V") {
            println("hawk 0.1.0")
            return 0
        }
        if arg == "--posix" {
            posix = true
            continue
        }
        if syntax.member(arg, "--safe -safe --sandbox") {
            safe = true
            continue
        }
        let flag = str.slice(arg, 1, 2)
        if !syntax.member(flag, "F v f e") {
            return error("unknown option " + display(arg))
        }
        var val = str.slice(arg, 2, n)
        if n == 2 {
            if i >= sys.argc() {
                if flag == "F" {
                    return error("no field separator")
                }
                if flag == "v" {
                    return error("no variable argument to -v")
                }
                if flag == "f" {
                    return error("no program filename")
                }
                return error("no program text after -e")
            }
            val = sys.arg(i)
            i += 1
        }
        if flag == "v" {
            let eq = str.find(val, "=")
            if eq <= 0 || !syntax.ident(str.slice(val, 0, eq)) {
                return error("invalid -v option argument: " + val)
            }
            pre.push(val)
        } else if flag == "F" {
            pre.push("=" + val)
        } else {
            parts.push(flag + val)
        }
    }
    if parts.len() == 0 {
        if i == sys.argc() {
            return error("missing program")
        }
        parts.push("e" + sys.arg(i))
        i += 1
    }
    while i < sys.argc() {
        files.push(sys.arg(i))
        i += 1
    }
    var src = Bytes.new()
    var labels = StrVec.new()
    var starts: Vec[i64] = Vec.new()
    var line = 1
    for j in 0..parts.len() {
        let part = parts.get(j)
        var code = str.slice(part, 1, str.len(part))
        var label = "<command-line>"
        let file = str.starts_with(part, "f")
        if file {
            label = code
            if code == "-" || (!posix && code == "/dev/stdin") {
                code = vm.stdin()
            } else {
                if safe {
                    return error("safe mode: -f " + code + " is disabled")
                }
                if !fs.exists(code) || fs.is_dir(code) {
                    return error("can't open file " + code)
                }
                code = fs.read_text(code)
            }
        }
        if j != 0 {
            src.push(10)
        }
        src.push_str(code)
        if file || parts.len() > 1 {
            labels.push(label)
            starts.push(line)
            line += str.count_byte(code, 10) + 1
        }
    }
    let code = str.replace_all(src.to_str(), "\r\n", "\n")
    var p = parser.init(code, safe, posix, labels, starts)
    p.files = labels
    p.starts = starts
    parser.parse(mut p)
    vm.run(p, pre, files)
}
