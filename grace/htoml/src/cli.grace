use std.str
use std.sys
use spec
use complete
use argv
use path
pub struct Options {
    pub cmd: i64, pub check: i64, pub tagged: i64, pub raw: i64, pub ignore: i64,
    pub place: i64, pub sort: i64, pub indent: i64, pub old: i64, pub first: i64,
    pub files: StrVec, pub literal: Vec[i64], pub get: StrVec, pub dest: StrVec,
    pub ops: StrVec, pub expr: StrVec, pub ver: StrVec
}
pub fn init() -> Options {
    var lit: Vec[i64] = Vec.new()
    Options { cmd:0, check:0, tagged:0, raw:0, ignore:0, place:0, sort:0, indent:2, old:0, first:0, files:StrVec.new(), literal:lit, get:StrVec.new(), dest:StrVec.new(), ops:StrVec.new(), expr:StrVec.new(), ver:StrVec.new() }
}
fn error(c: i64, text: str) -> i64 {
    eprintln("error: "+text+"\n\n"+spec.usage(c)+"\n\nFor more information, try '--help'.")
    2
}
fn fail_msg(text: str) -> i64 { eprintln("htoml"+text); 2 }
fn distance(a: str, b: str) -> i64 {
    let n = str.len(a); let m = str.len(b)
    if n > m+3 || m > n+3 { return 4 }
    let w = m+1
    var d: Vec[i64] = Vec.zeroed((n+1)*w)
    for i in 0..n+1 { d[i*w] = i }
    for j in 0..w { d[j] = j }
    for i in 1..n+1 {
        for j in 1..w {
            let k = i*w+j
            var x = d[k-w-1]
            if str.byte_at(a,i-1) != str.byte_at(b,j-1) { x += 1 }
            if x > d[k-1]+1 { x = d[k-1]+1 }
            if x > d[k-w]+1 { x = d[k-w]+1 }
            if i > 1 && j > 1 && str.byte_at(a,i-1) == str.byte_at(b,j-2) && str.byte_at(a,i-2) == str.byte_at(b,j-1) && x > d[k-2*w-2]+1 { x = d[k-2*w-2]+1 }
            d[k] = x
        }
    }
    d[n*w+m]
}
fn unexpected(c: i64, w: str, suggest: bool) -> i64 {
    let msg = "unexpected argument '"+w+"' found\n\n  tip: "
    if suggest && str.starts_with(w,"--") && str.len(w) > 4 {
        var opts = spec.options(c)
        if c > 0 { opts.push("toml") }
        opts.push("help"); opts.push("version")
        let key = str.slice(w,2,str.len(w))
        var best = 3; if str.len(key) > 6 { best = 4 }
        var idx = -1
        for j in 0..opts.len() {
            let d = distance(key,opts.get(j))
            if d < best { idx = j; best = d }
        }
        if idx >= 0 { return error(c,msg+"a similar argument exists: '--"+opts.get(idx)+"'") }
    }
    error(c,msg+"to pass '"+w+"' as a value, use '-- "+w+"'")
}
fn valid(c: i64, i: i64, text: str) -> bool {
    let b = Bytes.from_str(text)
    let k = argv.invalid_at(b)
    if k < 0 { return true }
    var x = 0
    if k < b.len() { x = b[k] }
    error(c,"argument "+str.from_i64(i)+" is not valid UTF-8 (byte "+str.from_i64(k)+": 0x"+argv.hex(x)+")")
    false
}
fn known(c: i64, s: str) -> bool {
    if s == "toml" || s == "help" || s == "help-all" || s == "version" || s == "completions" { return true }
    let v = spec.options(c)
    for i in 0..v.len() { if s == v.get(i) { return true } }
    false
}
fn indent_value(t: str) -> i64 {
    var i = 0
    if str.starts_with(t,"+") { i = 1 }
    let n = str.len(t)
    if i == n { return -1 }
    var x = 0
    while i < n {
        let d = str.byte_at(t,i)-48
        if d < 0 || d > 9 { return -1 }
        if x < 100 { x = x*10+d }
        i += 1
    }
    if x > 64 {
        let v = str.trim(t)
        var j = 0
        while j < n && (str.byte_at(v,j) == 43 || str.byte_at(v,j) == 48) { j += 1 }
        if n-j > 20 || (n-j == 20 && str.cmp(str.slice(t,j,n),"18446744073709551615") > 0) { return -2 }
    }
    x
}
fn flag(mut o: Options, s: str, val: str) -> i64 {
    if s == "toml" { o.ver.push(val) }
    if s == "check" { o.check = 1 }
    if s == "tagged" { o.tagged = 1 }
    if s == "get" { o.get.push(val) }
    if s == "set" || s == "set-str" || s == "del" { o.ops.push(s); o.expr.push(val) }
    if s == "output" { o.dest.push(val) }
    if s == "in-place" { o.place = 1 }
    if s == "string" || s == "raw" { o.raw = 1 }
    if s == "if-exists" { o.ignore = 1 }
    if s == "sort-keys" { o.sort = 1 }
    if s == "indent" {
        o.indent = indent_value(val)
        if o.indent == -2 { return error(o.cmd,"invalid value '"+val+"' for '--indent <N>': expected a number at most 18446744073709551615") }
        if o.indent < 0 { return error(o.cmd,"invalid value '"+val+"' for '--indent <N>': expected a number") }
    }
    0
}
fn short_opt(x: str) -> str {
    if x == "i" { return "in-place" }
    if x == "o" { return "output" }
    if x == "h" { return "help" }
    if x == "V" { return "version" }
    ""
}
fn parse_raw(mut o: Options, words: StrVec) -> i64 {
    var local = StrVec.new()
    var info = StrVec.new()
    var info_cmd = 0
    var literal = 0
    var i = 1
    while i < words.len() {
        let w = words.get(i)
        let n = str.len(w)
        if w == "--" && literal == 0 { literal = 1; i += 1; continue }
        if literal == 0 && o.cmd == 0 && o.files.len() == 0 && (w == "fmt" || w == "set" || w == "del") {
            for j in 1..4 { if w == spec.command(j) { o.cmd = j } }
            if local.len() > 0 && info.len() == 0 { return unexpected(o.cmd,local.get(0),false) }
            i += 1; continue
        }
        if literal == 1 || n < 2 || str.byte_at(w,0) != 45 {
            if o.cmd == 3 && o.files.len() == 0 && !valid(o.cmd,i,w) { return 2 }
            if o.cmd == 3 && o.files.len() >= 2 && info.len() == 0 { return error(3,"unexpected argument '"+w+"' found") }
            o.files.push(w); o.literal.push(literal); i += 1; continue
        }
        let long = str.byte_at(w,1) == 45
        var k = 1
        if long { k = 2 }
        while k < n {
            let from = k
            if long { while k < n && str.byte_at(w,k) != 61 { k += 1 } }
            else { k += 1; while k < n && (str.byte_at(w,k)&192) == 128 { k += 1 } }
            let piece = str.slice(w,from,k)
            var names = StrVec.new()
            if long { names.push(piece) } else { names.push(short_opt(piece)) }
            let s = names.get(0)
            let shown = str.slice(w,0,k)
            if !valid(o.cmd,i,shown) { return 2 }
            if !known(o.cmd,s) {
                // Once the option scan loses its grammar, trailing words can no
                // longer be exempted as raw OS paths, even after --help.
                if info.len() > 0 {
                    var context = o.cmd
                    for rest in i+1..words.len() {
                        let arg = words.get(rest)
                        if context == 0 {
                            for j in 1..4 { if arg == spec.command(j) { context = j } }
                        }
                        if !valid(context,rest,arg) { return 2 }
                    }
                    i = words.len(); break
                }
                if !long { return unexpected(o.cmd,"-"+piece,false) }
                if piece == "" { return unexpected(o.cmd,w,false) }
                return unexpected(o.cmd,shown,true)
            }
            let label = spec.label(s)
            var values = StrVec.new()
            if label != "" || s == "completions" {
                if k < n {
                    if long { k += 1 }
                    values.push(str.slice(w,k,n)); k = n
                    if s != "output" && !valid(o.cmd,i,w) { return 2 }
                } else {
                    if i+1 == words.len() {
                        if info.len() > 0 { break }
                        var suffix = ""
                        if label != "" { suffix = " <"+label+">" }
                        return error(o.cmd,"a value is required for '--"+s+suffix+"' but none was supplied")
                    }
                    i += 1; values.push(words.get(i))
                    if s != "output" && !valid(o.cmd,i,values.get(0)) { return 2 }
                }
            } else {
                if long && k < n {
                    if info.len() > 0 { break }
                    return error(o.cmd,"unexpected value '"+str.slice(w,k+1,n)+"' for '--"+s+"' found; no more were expected")
                }
                values.push("")
            }
            if info.len() > 0 { continue }
            let val = values.get(0)
            if s == "help" || s == "help-all" || s == "version" || s == "completions" {
                info_cmd = o.cmd
                if s == "completions" {
                    if val != "bash" && val != "zsh" && val != "fish" { return error(o.cmd,"invalid value '"+val+"' for '--completions': expected bash, zsh or fish") }
                    info.push(val)
                } else { info.push(s) }
            } else {
                if s != "toml" { local.push(shown) }
                if flag(mut o,s,val) != 0 { return 2 }
            }
        }
        i += 1
    }
    if info.len() > 0 {
        let task = info.get(0)
        if task == "version" { println("htoml 0.1.0") } else if task == "help" || task == "help-all" { spec.help(info_cmd) } else { complete.script(task) }
        return -1
    }
    0
}
pub fn stdin_at(o: Options, i: i64) -> bool { o.literal[i] == 0 && o.files.get(i) == "-" }
fn subcommand(mut o: Options) -> i64 {
    let n = o.files.len()
    if o.cmd == 3 {
        if n == 0 { return error(3,"the following required arguments were not provided:\n  <PATH>") }
        o.ops.push("del"); o.expr.push(o.files.get(0)); o.first = 1
        if path.validate(o.expr.get(0),"htoml: del",o.old == 1,false) < 0 { return 2 }
    }
    if o.cmd != 2 { return 0 }
    let expected = " set: expected PATH=VALUE [FILE] or PATH VALUE [FILE]"
    if n == 0 { return fail_msg(expected) }
    let first = o.files.get(0)
    if !str.is_valid_utf8(first) { return fail_msg(": set: argument is not valid UTF-8") }
    if path.validate(first,"",o.old == 1,true) >= 0 { o.first = 1 } else { o.first = 2 }
    if n < o.first { return fail_msg(expected) }
    if n > o.first+1 { return fail_msg(" set: unexpected extra argument") }
    o.ops.push("set")
    if o.first == 1 { o.expr.push(first) } else {
        if path.validate(first,"htoml set",o.old == 1,false) < 0 { return 2 }
        let v = o.files.get(1)
        if !str.is_valid_utf8(v) { return fail_msg(": set: argument is not valid UTF-8") }
        o.expr.push(first+"="+v)
    }
    0
}
pub fn parse(mut o: Options) -> i64 {
    var words = StrVec.with_capacity(sys.argc())
    for i in 0..sys.argc() { words.push(sys.arg(i)) }
    parse_words(mut o,words)
}
pub fn parse_words(mut o: Options, words: StrVec) -> i64 {
    let status = parse_raw(mut o,words)
    if status != 0 { return status }
    if o.ver.len() > 0 {
        let v = o.ver.get(o.ver.len()-1)
        if v == "1.0" || v == "1.0.0" { o.old = 1 } else if v != "1.1" && v != "1.1.0" { return fail_msg(": unsupported TOML version '"+v+"' (expected 1.0 or 1.1)") }
    }
    if subcommand(mut o) != 0 { return 2 }
    if o.files.len() == o.first { o.files.push("-"); o.literal.push(0) }
    let many = o.files.len()-o.first > 1
    let output = o.dest.len() > 0
    if o.cmd == 1 {
        if o.indent > 64 { return fail_msg(" fmt: --indent must be between 0 and 64") }
        if o.check == 1 && o.place == 1 { return fail_msg(" fmt: --check and --in-place cannot be used together") }
        if o.check == 1 && output { return fail_msg(" fmt: --check and --output cannot be used together") }
        if o.place == 1 && output { return fail_msg(" fmt: --in-place and --output cannot be used together") }
        if o.place == 1 {
            for i in 0..o.files.len() { if stdin_at(o,i) { return fail_msg(" fmt: --in-place requires FILE operands (cannot format stdin in place)") } }
        }
        if output && many { return fail_msg(" fmt: --output accepts at most one input FILE") }
        if o.place == 0 && o.check == 0 && many { return fail_msg(" fmt: multiple files require --in-place or --check") }
        return 0
    }
    if o.ops.len() > 0 {
        if o.check == 1 || o.tagged == 1 || o.get.len() > 0 { return fail_msg(": --set/--del cannot be combined with --check, --get, or --tagged") }
        var set = false; var del = false
        for i in 0..o.ops.len() { if o.ops.get(i) == "set" { set = true }; if o.ops.get(i) == "del" { del = true } }
        if o.raw == 1 && !set { return fail_msg(": --string requires --set") }
        if o.ignore == 1 && !del { return fail_msg(": --if-exists requires --del") }
        if many { return fail_msg(": multiple files require --check") }
        var prefix = ""
        if o.cmd == 0 {
            let order = str.split("set set-str del"," ")
            for j in 0..3 {
                let op = order.get(j)
                for i in 0..o.ops.len() {
                    if o.ops.get(i) == op && path.validate(o.expr.get(i),"htoml: --"+op,o.old == 1,op != "del") < 0 { return 2 }
                }
            }
        } else { prefix = " "+spec.command(o.cmd) }
        if o.place == 1 && output { return fail_msg(prefix+": --in-place and --output cannot be used together") }
        if o.place == 1 && stdin_at(o,o.first) { return fail_msg(prefix+": --in-place requires a FILE operand (cannot edit stdin in place)") }
        return 0
    }
    if o.place+o.raw+o.ignore > 0 { return fail_msg(": --in-place, --string, and --if-exists require --set or --del") }
    if output { return fail_msg(": --output requires --set, --del, or fmt") }
    if o.get.len() > 0 && o.check == 1 { return fail_msg(": --check and --get cannot be used together") }
    if many && o.check == 0 { return fail_msg(": multiple files require --check") }
    if o.get.len() > 0 && path.validate(o.get.get(o.get.len()-1),"htoml: --get",o.old == 1,false) < 0 { return 2 }
    0
}
