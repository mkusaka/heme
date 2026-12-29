use std.str
use std.sys
use std.io
use std.fs
use std.collections.{Dict,StrMap}
use parser.{Program}
use parser
use value
use syntax
use record
use fmt
use regex_ere
use regex
use matcher
use matcher.{Cache}
use casing
use tape
use tape.{Code}
use ir
use builtins
use num
use std.time
use streams
use array
use array.{ArrayIndex}

struct Registers {
    pub numbers: Vec[f64], pub tags: Vec[i64], pub arena: Bytes, pub threshold: i64,
    pub tail: i64, pub room: i64, pub tailChars: i64
}

struct VM {
    pub code: Code, pub patterns: Cache,
    pub row: i64, pub buffered: bool, pub cursor: i64, pub nf: i64, pub nr: i64, pub fnr: i64,
    pub rsByte: i64, pub fsByte: i64, pub normalOutput: bool, pub advanced: bool,
    // Dense insertion-ordered pairs follow the stack. Buckets store index+1.
    pub splitOwner: i64, pub splitBase: i64, pub splitEnd: i64,
    pub firstPair: i64, pub stackBase: i64, pub used: i64,
    pub heads: Vec[i64], pub hashes: Vec[i64], pub ownersByKey: Vec[i64], pub counts: Vec[i64],
    pub backed: bool, pub pendingMatch: bool, pub matchAt: i64, pub matchSize: i64,
    pub frames: Vec[i64],
    pub regs: Registers,
    pub vars: Dict,
    pub arrays: StrMap,
    pub index: ArrayIndex,
    pub output: Bytes, pub memory: bool, pub streamed: bool,
    pub utf: bool,
    pub safe: bool,
    pub posix: bool,
    pub flow: str,
    pub status: i64,
    pub result: str,
    pub data: Bytes,
    pub pos: i64,
    pub file: i64,
    pub opened: bool, pub fromStdin: bool,
    pub allowed: StrMap,
    pub stream: Dict,
    pub kinds: StrMap,
    pub serial: i64,
    pub depth: i64,
    pub aliases: Dict,
    pub active: Vec[i64],
    pub seed: i64,
    pub rng: Vec[i64],
    pub jobs: StrVec, pub pipeBuffer: Bytes, pub pipeOwner: i64, pub pipeNode: i64,
    pub pipeid: StrMap,
    pub fragments: StrVec,
    pub owners: Vec[i64]
}

fn pipe_result(v: VM, cmd: str, id: i64, mut status: i64) -> str with fs.Read + fs.Write {
    if id == v.pipeOwner && v.owners.len() == 0 && v.pipeBuffer.find_byte(192,0) < 0 {
        let input = v.pipeBuffer.to_str()
        return streams.write_plain(cmd,input,mut status)
    }
    var data = Bytes.new()
    for i in 0..v.owners.len() {
        if v.owners[i] == id {
            data.push_str(v.fragments.get(i))
        }
    }
    if id == v.pipeOwner { appendRange(mut data,v.pipeBuffer,0,v.pipeBuffer.len()) }
    let encoded = data.to_str()
    streams.write_pipe(cmd,encoded,mut status)
}

fn flush_stdout(mut v: VM) with fs.Write {
    if v.output.len() == 0 { return }
    let data = syntax.decode(v.output.to_str())
    if data.find_byte(0, 0) < 0 {
        io.print(data.to_str())
        io.flush()
    } else {
        fs.write_bytes("/dev/stdout", data)
    }
    v.output.clear(); v.streamed = true
}

fn drain(mut v: VM) {
    if !v.memory && v.output.len() >= 65536 && v.output.find_byte(192,0) < 0 {
        let chunk = v.output.to_str(); io.print(chunk); v.output.clear(); v.streamed = true
    }
}
fn flush(v: VM) with fs.Read + fs.Write {
    if v.streamed { io.flush() }
    if v.jobs.len() == 0 && v.output.find_byte(192,0) < 0 {
        if v.streamed { io.print(v.output.to_str()); io.flush() }
        else if v.output.len() > 0 { fs.write_bytes("/dev/stdout",v.output) }
        return
    }
    var data = Bytes.from_str(v.output.to_str())
    var status = 0
    for i in 0..v.jobs.len() {
        let cmd = v.jobs.get(i)
        if v.pipeid.get_or(cmd, 0 - 1) == i {
            data.push_str(pipe_result(v, cmd, i, mut status))
        }
    }
    if data.len() > 0 {
        fs.write_bytes("/dev/stdout", syntax.decode(data.to_str()))
    }
}

fn fail(v: VM, s: str) with fs.Read + fs.Write {
    flush(v)
    var prefix = "hawk: "
    if v.safe {
        prefix = prefix + "safe mode: "
    }
    eprintln(prefix + s)
    sys.exit(2)
}

fn text(v: VM, x: str) -> str {
    value.text(x, value.raw(v.vars.get("CONVFMT")))
}

fn get(v: VM, k: str) -> str {
    text(v, v.vars.get(k))
}

fn count(v: VM, k: str) -> i64 {
    value.intv(v.vars.get(k))
}

fn seti(mut v: VM, k: str, n: i64) {
    v.vars.set(k, value.integer(n))
}

fn field(i: i64) -> str {
    "$" + str.from_i64(i)
}

fn validate(v: VM, pat: str) with fs.Read + fs.Write {
    let msg = regex_ere.error(pat, v.utf)
    if msg != "" {
        fail(v, msg)
    }
}

fn load(mut v: VM, s: str) with fs.Read + fs.Write {
    if record.length(get(v, "FS"), v.utf) > 1 {
        validate(v, get(v, "FS"))
    }
    v.vars.set("$0", value.input(s))
    let a = record.split(s, get(v, "FS"), v.utf, get(v, "RS") == "")
    seti(mut v, "NF", a.len())
    for i in 0..a.len() {
        v.vars.set(field(i + 1), value.input(a.get(i)))
    }
}

fn store(mut v: VM, k: str, x: str) with fs.Read + fs.Write {
    if k == "NR" || k == "FNR" {
        if str.starts_with(x, "n") {
            seti(mut v, k, value.intv(x))
        } else {
            v.vars.set(k, x)
        }
        return
    }
    if k == "$0" {
        load(mut v, text(v, x))
        v.vars.set(k, x)
        return
    }
    if k == "NF" || str.starts_with(k, "$") {
        let old = count(v, "NF")
        var n = old
        var id = 0
        if k == "NF" {
            n = value.intv(x)
        } else {
            id = str.parse_i64_or(value.raw(k), 0)
            if id > n {
                n = id
            }
        }
        if n < 0 || n > 1000000 {
            fail(v, "NF set to negative or out of range value")
        }
        var b = Bytes.new()
        let sep = get(v, "OFS")
        for i in 0..n {
            let f = field(i + 1)
            if i >= old {
                v.vars.set(f, "s")
            }
            if i + 1 == id {
                v.vars.set(f, x)
            }
            if i > 0 {
                b.push_str(sep)
            }
            b.push_str(get(v, f))
        }
        seti(mut v, "NF", n)
        if k == "NF" && !str.starts_with(x, "n") {
            v.vars.set(k, x)
        }
        v.vars.set("$0", "s" + b.to_str())
        return
    }
    v.vars.set(k, x)
}

fn name(v: VM, s: str) -> str {
    if v.depth == 0 {
        return s
    }
    v.aliases.get_or(str.from_i64(v.depth) + ":" + s, s)
}

fn prefix(a: str) -> str {
    "[" + a + "]"
}

fn insert(mut v: VM, a: str, key: str, x: str) {
    let k = prefix(a) + key
    if !v.vars.contains(k) {
        array.link_key(mut v.index, a, k)
        v.arrays.insert(a, v.arrays.get_or(a, 0) + 1)
    }
    v.vars.set(k, x)
}

fn remove_key(mut v: VM, a: str, k: str) {
    if v.vars.remove(k) {
        v.arrays.insert(a, v.arrays.get_or(a, 0) - 1)
    }
}

fn clear(mut v: VM, a: str) {
    array.clear_keys(mut v.index, mut v.vars, a)
    v.arrays.insert(a, 0)
}

fn assign_arg(mut v: VM, p: Program, s: str) -> bool with fs.Read + fs.Write {
    let eq = str.find(s, "=")
    if eq <= 0 {
        return false
    }
    let a = str.slice(s, 0, eq)
    if !syntax.ident(a) {
        return false
    }
    if p.funcs.get_or(a, 0) != 0 {
        fail(v, "can't assign to " + a + "; it's a function")
    }
    if str.contains(s, "\n") {
        fail(v, "newline in string")
    }
    if v.kinds.get_or(a, 0) == 2 || v.arrays.get_or(a, 0 - 1) >= 0 {
        fail(v, "can't assign to " + a + "; it's an array name")
    }
    store(mut v, a, value.input(syntax.escapes(str.slice(s, eq + 1, str.len(s)), true)))
    let target = v.code.slots.get_or(a,0)
    if target > 0 { put(mut v.regs,target,v.vars.get(a)) }
    true
}

pub fn stdin() -> str {
    streams.stdin()
}

fn nextfile(mut v: VM, p: Program) -> bool with fs.Read + fs.Write {
    var path = ""
    while v.file < count(v, "ARGC") {
        path = get(v, "[ARGV]" + str.from_i64(v.file))
        v.file += 1
        if path != "" && !assign_arg(mut v, p, path) {
            break
        }
        path = ""
    }
    if path == "" && v.opened {
        return false
    }
    v.opened = true; v.fromStdin = false
    v.pos = 0
    seti(mut v, "FNR", 0)
    v.vars.set("FILENAME", "s" + path)
    if path == "" || path == "-" || (!v.posix && path == "/dev/stdin") {
        v.data.clear(); v.fromStdin = true
        return true
    }
    if v.safe && v.allowed.get_or(path, 0) == 0 {
        fail(v, "opening " + path + " is disabled in safe mode")
    }
    if !fs.exists(path) {
        fail(v, "can't open file " + path)
    }
    if fs.is_dir(path) {
        fail(v, "error reading input: Is a directory")
    }
    // Keep a single reusable file buffer. Assigning the read result to a
    // field on every file loses the previous payload in Grace 0.2.12.
    let data = fs.read_bytes(path)
    v.data.clear()
    if data.find_byte(0,0) >= 0 || data.find_byte(192,0) >= 0 {
        for j in 0..data.len() { syntax.put(mut v.data,data[j]) }
    } else { appendRange(mut v.data,data,0,data.len()) }
    true
}

// Grace exposes no binary file handle. For stdin only, consume through
// the current separator without reading past it (RS can change at any rule).
// A one-byte read is necessary to distinguish NUL from the end of a str.
fn fillStdin(mut v: VM,sep: i64) -> bool {
    v.data.clear(); v.pos = 0
    while !sys.stdin_eof() {
        let piece = sys.read_stdin_bytes(1)
        if sys.stdin_eof() { break }
        let byte = str.byte_at(piece,0)
        syntax.put(mut v.data,byte)
        if byte == sep { return true }
    }
    v.fromStdin = false
    v.data.len() > 0
}
fn increment(mut v: VM, k: str) {
    let raw = value.raw(v.vars.get(k))
    let old = str.parse_i64_or(raw, count(v, k))
    if old < 9223372036854775807 {
        seti(mut v, k, old + 1)
    }
}

fn readmain(mut v: VM, p: Program) -> str with fs.Read + fs.Write {
    while true {
        if v.pos >= v.data.len() {
            if v.fromStdin && fillStdin(mut v,single(get(v,"RS"))) { continue }
            if !nextfile(mut v, p) {
                return ""
            }
            continue
        }
        let rs = get(v, "RS")
        var rec = ""
        if str.len(rs) == 1 {
            var end = v.data.find_byte(str.byte_at(rs, 0), v.pos)
            if end < 0 {
                end = v.data.len()
            }
            rec = "s" + v.data.slice_str(v.pos, end - v.pos)
            v.pos = end + 1
        } else {
            if !v.posix && record.length(rs, v.utf) > 1 {
                validate(v, rs)
            }
            var pos = v.pos
            rec = record.next_record(v.data.to_str(), mut pos, rs, v.posix, v.utf)
            v.pos = pos
            if rec == "" {
                continue
            }
        }
        increment(mut v, "NR")
        increment(mut v, "FNR")
        return value.input(value.raw(rec))
    }
    ""
}

fn keys(mut v: VM, p: Program, h: i64) -> str with fs.Read + fs.Write {
    var i = h
    var s = ""
    while i != 0 {
        if i != h {
            s = s + get(v, "SUBSEP")
        }
        let x = eval(mut v, p, i)
        s = s + text(v, x)
        i = p.link[i]
    }
    s
}

fn address(mut v: VM, p: Program, i: i64) -> str with fs.Read + fs.Write {
    let op = p.ops.get(i)
    if op == "$" {
        let id = value.intv(eval(mut v, p, p.a[i]))
        if id < 0 || id > 1000000 {
            fail(v, "trying to access out of range field")
        }
        return field(id)
    }
    let a = name(v, value.raw(op))
    if str.starts_with(op, "[") {
        let key = keys(mut v, p, p.a[i])
        let k = prefix(a) + key
        if !v.vars.contains(k) {
            var x = ""
            if a == "ENVIRON" && !v.safe && sys.has_env(key) {
                x = value.input(sys.env(key))
            }
            insert(mut v, a, key, x)
        }
        return k
    }
    a
}

fn pattern(mut v: VM, p: Program, i: i64) -> str with fs.Read + fs.Write {
    let op = p.ops.get(i)
    if str.starts_with(op, "R") {
        return value.raw(op)
    }
    let x = eval(mut v, p, i)
    text(v, x)
}

fn find(v: VM, s: str, pat: str) -> Vec[i64] with fs.Read + fs.Write {
    validate(v, pat)
    let r = regex_ere.compile(pat, v.utf, false)
    let t = syntax.decode(s)
    regex_ere.find_encoded(r, t, 0, regex_ere.boundaries(s, t))
}

fn subst(mut v: VM, key: str, pat: str, repl: str, all: bool) -> str with fs.Read + fs.Write {
    let s = get(v, key)
    let t = syntax.decode(s)
    let offsets = regex_ere.boundaries(s, t)
    let end = str.len(s)
    validate(v, pat)
    let r = regex_ere.compile(pat, v.utf, false)
    var at = 0
    var origin = 0
    var n = 0
    var last = 0 - 1
    var out = Bytes.new()
    while at <= end {
        let h = regex_ere.find_encoded(r, t, at, offsets)
        if h.len() == 0 {
            break
        }
        let a = h[0]
        let b = h[1]
        at = b
        if a == b {
            at += record.step(s, a, v.utf)
            if a == last {
                continue
            }
        }
        out.push_str(str.slice(s, origin, a))
        var j = 0
        while j < str.len(repl) {
            let c = str.byte_at(repl, j)
            j += 1
            if c == 38 {
                out.push_str(str.slice(s, a, b))
            } else if c == 92 && (str.byte_at(repl, j) == 38 || (str.byte_at(repl, j) == 92 && (v.posix || str.byte_at(repl, j + 1) == 38 || str.byte_at(repl, j + 1) == 92))) {
                out.push(str.byte_at(repl, j))
                j += 1
            } else {
                out.push(c)
            }
        }
        origin = b
        last = b
        n += 1
        if !all {
            break
        }
    }
    if n > 0 {
        out.push_str(str.slice(s, origin, end))
        store(mut v, key, "s" + out.to_str())
    }
    value.integer(n)
}

fn collect(mut v: VM, p: Program, h: i64) -> StrVec with fs.Read + fs.Write {
    var i = h
    var a = StrVec.new()
    while i != 0 {
        a.push(eval(mut v, p, i))
        i = p.link[i]
    }
    a
}

fn bind_args(mut v: VM, p: Program, id: i64, h: i64) with fs.Read + fs.Write {
    if v.depth >= 100000 {
        fail(v, "function call nesting too deep")
    }
    v.serial += 1
    let frame = ":" + str.from_i64(v.serial) + ":"
    var arg = h
    var param = p.a[id]
    let level = str.from_i64(v.depth + 1) + ":"
    while param != 0 {
        let local = level + p.ops.get(param)
        var key = frame + p.ops.get(param)
        let op = p.ops.get(arg)
        let a = name(v, value.raw(op))
        if str.starts_with(op, "@") && (v.kinds.get_or(a, 0) == 2 || v.arrays.get_or(a, 0 - 1) >= 0 || v.kinds.get_or(":" + str.from_i64(param), 0) == 2) {
            key = a
        } else {
            let x = eval(mut v, p, arg)
            v.vars.set(key, x)
        }
        v.aliases.set(local, key)
        arg = p.link[arg]
        param = p.link[param]
    }
    while arg != 0 {
        eval(mut v, p, arg)
        arg = p.link[arg]
    }
    v.depth += 1
}

// Return expressions run on an explicit continuation stack. Keep the left
// operand until the right-hand call has unwound, preserving AWK evaluation order.
fn call_user(mut v: VM, p: Program, f: str, h: i64) -> str with fs.Read + fs.Write {
    let base = v.depth
    var id = p.funcs.get_or(f, 0)
    var args = h
    var operators = StrVec.new()
    var left = StrVec.new()
    var result = ""
    while true {
        bind_args(mut v, p, id, args)
        v.result = ""
        eval(mut v, p, p.b[id])
        if v.flow != "return" {
            break
        }
        v.flow = ""
        var x = str.parse_i64_or(v.result, 0)
        while x != 0 {
            let op = p.ops.get(x)
            if op == "group" {
                x = p.a[x]
                continue
            }
            if op == "?" {
                if value.truth(eval(mut v, p, p.a[x])) {
                    x = p.b[x]
                } else {
                    x = p.c[x]
                }
                continue
            }
            if syntax.member(op, "+ - * / % ^ cat == != < > <= >=") {
                left.push(eval(mut v, p, p.a[x]))
                operators.push(op)
                x = p.b[x]
                continue
            }
            break
        }
        let op = p.ops.get(x)
        if str.starts_with(op, "!") && p.funcs.get_or(value.raw(op), 0) > 0 {
            id = p.funcs.get_or(value.raw(op), 0)
            args = p.a[x]
            continue
        }
        result = eval(mut v, p, x)
        break
    }
    v.depth = base
    var k = operators.len()
    while k > 0 && v.flow == "" {
        k -= 1
        result = binary(v, operators.get(k), left.get(k), result)
    }
    result
}

fn call(mut v: VM, p: Program, f: str, h: i64) -> str with fs.Read + fs.Write {
    if !syntax.builtin(f) {
        return call_user(mut v, p, f, h)
    }
    let j = p.link[h]
    let k = p.link[j]
    if f == "sprintf" {
        let all = collect(mut v, p, h)
        return "s" + fmt.format(all, get(v, "CONVFMT"), v.utf, v.output)
    }
    if f == "sub" || f == "gsub" {
        let pat = pattern(mut v, p, h)
        let rep = eval(mut v, p, j)
        var key = "$0"
        if k != 0 {
            key = address(mut v, p, k)
        }
        return subst(mut v, key, pat, text(v, rep), f == "gsub")
    }
    if f == "length" && str.starts_with(p.ops.get(h), "@") {
        let a = name(v, value.raw(p.ops.get(h)))
        let n = v.arrays.get_or(a, 0 - 1)
        if n >= 0 {
            return value.integer(n)
        }
    }
    var x = eval(mut v, p, h)
    if h == 0 && f == "length" {
        x = v.vars.get("$0")
    }
    let s = text(v, x)
    if f == "length" {
        return value.integer(record.length(s, v.utf))
    }
    if f == "tolower" || f == "toupper" {
        return "s" + record.case_map(s, f == "toupper", v.utf)
    }
    if f == "split" {
        let a = name(v, value.raw(p.ops.get(j)))
        var sep = get(v, "FS")
        if k != 0 {
            sep = pattern(mut v, p, k)
        }
        if str.starts_with(p.ops.get(k), "R") && sep != "" {
            sep = "(" + sep + ")"
        }
        if record.length(sep, v.utf) > 1 {
            validate(v, sep)
        }
        let parts = record.split(s, sep, v.utf, false)
        clear(mut v, a)
        for q in 0..parts.len() {
            insert(mut v, a, str.from_i64(q + 1), value.input(parts.get(q)))
        }
        return value.integer(parts.len())
    }
    if f == "match" {
        let pat = pattern(mut v, p, j)
        let hit = find(v, s, pat)
        var start = 0
        var size = 0 - 1
        if hit.len() > 0 {
            start = 1 + record.length(str.slice(s, 0, hit[0]), v.utf)
            size = record.length(str.slice(s, hit[0], hit[1]), v.utf)
        }
        seti(mut v, "RSTART", start)
        seti(mut v, "RLENGTH", size)
        return value.integer(start)
    }
    let y = eval(mut v, p, j)
    if f == "substr" {
        var n = str.len(s)
        if k != 0 {
            n = value.intv(eval(mut v, p, k))
        }
        return "s" + record.substr(s, value.intv(y), n, v.utf)
    }
    if f == "index" {
        let off = str.find(s, text(v, y))
        if off < 0 {
            return "n0"
        }
        return value.integer(1 + record.length(str.slice(s, 0, off), v.utf))
    }
    if f == "int" {
        let z = value.num(x)
        if !num.finite(z) || z >= 9223372036854775808.0 || z < (0.0 - 9223372036854775808.0) {
            return value.number(z)
        }
        return value.integer(value.intv(x))
    }
    if f == "rand" {
        return value.number(builtins.rand(mut v.rng))
    }
    if f == "srand" {
        var seed = value.intv(x)
        if h == 0 {
            seed = time.unix_sec()
        }
        let old = v.seed
        v.seed = seed
        v.rng = builtins.rand_state(seed)
        return value.integer(old)
    }
    if syntax.member(f, "sin cos atan2 exp log sqrt") {
        return value.number(builtins.math(f, value.num(x), value.num(y)))
    }
    if f == "system" {
        if v.safe { fail(v, "system is unsafe") }
        flush_stdout(mut v)
        return value.integer(streams.run_system(s))
    }
    if f == "close" {
        let id = v.pipeid.get_or(s, 0 - 1)
        if id >= 0 {
            var status = 0
            let out = pipe_result(v, s, id, mut status)
            v.output.push_str(out)
            v.pipeid.remove(s)
            if v.pipeOwner == id { v.pipeBuffer.clear(); v.pipeOwner = 0-1; v.pipeNode = 0 }
            return value.integer(status)
        }
        if v.stream.remove("pipe:" + s) {
            return v.stream.get("status:" + s)
        }
        if v.stream.remove(s) {
            return "n0"
        }
        return "n-1"
    }
    if f == "fflush" {
        if s == "" || s == "/dev/stdout" { flush_stdout(mut v) }
        if s != "" && s != "/dev/stdout" && s != "/dev/stderr" && !v.stream.contains(s) && v.pipeid.get_or(s, 0 - 1) < 0 {
            return "n-1"
        }
        return "n0"
    }
    fail(v, f + " is not supported")
    ""
}

fn output(mut v: VM, p: Program, i: i64) with fs.Read + fs.Write {
    var h = p.a[i]
    if p.ops.get(h) == "group" && p.link[h] == 0 {
        h = p.a[h]
    }
    let vals = collect(mut v, p, h)
    if v.flow != "" { return }
    render(mut v,p,i,h,vals)
}
fn render(mut v: VM,p: Program,i: i64,h: i64,vals: StrVec) with fs.Read + fs.Write {
    var out = Bytes.new()
    if p.ops.get(i) == "printf" {
        out.push_str(fmt.format(vals, get(v, "CONVFMT"), v.utf, v.output))
    } else {
        if h == 0 {
            out.push_str(value.text(v.vars.get("$0"), get(v, "OFMT")))
        }
        for j in 0..vals.len() {
            if j > 0 {
                out.push_str(get(v, "OFS"))
            }
            out.push_str(value.text(vals.get(j), get(v, "OFMT")))
        }
        out.push_str(get(v, "ORS"))
    }
    if p.b[i] == 0 {
        v.output.push_str(out.to_str())
        return
    }
    let op = p.ops.get(p.c[i])
    let target = eval(mut v, p, p.b[i])
    let path = text(v, target)
    var old = ""
    if path == "" {
        fail(v, "null file name in print or getline")
    }
    if op == "|" {
        if v.safe { fail(v, "print | is unsafe") }
        var id = v.pipeid.get_or(path, 0 - 1)
        if id < 0 {
            id = v.jobs.len()
            v.jobs.push(path)
            v.pipeid.insert(path, id)
        }
        if id == v.pipeOwner { v.pipeBuffer.push_str(out.to_str()) }
        else { v.fragments.push(out.to_str()); v.owners.push(id) }
        return
    }
    if path == "/dev/stdout" {
        v.output.push_str(out.to_str())
        return
    }
    if path == "/dev/stderr" || path == "/dev/null" {
        fs.write_bytes(path, syntax.decode(out.to_str()))
        return
    }
    if (op == ">>" || v.stream.contains(path)) && fs.exists(path) {
        old = syntax.encode(fs.read_bytes(path))
    }
    if !fs.write_bytes(path, syntax.decode(old + out.to_str())) {
        fail(v, "can't open file " + path)
    }
    v.stream.set(path, "w")
}

fn loops(mut v: VM, p: Program, i: i64) with fs.Read + fs.Write {
    let op = p.ops.get(i)
    let a = p.a[i]
    var cond = a
    var step = 0
    var first = op == "do"
    if op == "for" && p.ops.get(a) == "in" {
        let key = address(mut v, p, p.a[a])
        let array = name(v, value.raw(p.ops.get(p.b[a])))
        let pre = prefix(array)
        let limit = v.index.keys.len()
        var cursor = v.index.first.get_or(array, -1)
        while cursor >= 0 && cursor < limit {
            let j = cursor
            cursor = v.index.next[j]
            let k = v.index.keys.get(j)
            if v.vars.contains(k) && v.index.live.get_or(k, -1) == j {
                store(mut v, key, "s" + str.slice(k, str.len(pre), str.len(k)))
                eval(mut v, p, p.b[i])
                if v.flow == "continue" {
                    v.flow = ""
                }
                if v.flow != "" {
                    break
                }
            }
        }
    } else {
        if op == "for" {
            eval(mut v, p, p.a[a])
            cond = p.b[a]
            step = p.c[a]
        }
        while v.flow == "" {
            if !first && cond != 0 && !value.truth(eval(mut v, p, cond)) {
                break
            }
            first = false
            eval(mut v, p, p.b[i])
            if v.flow == "continue" {
                v.flow = ""
            }
            if v.flow != "" {
                break
            }
            eval(mut v, p, step)
        }
    }
    if v.flow == "break" {
        v.flow = ""
    }
}

fn compareText(a: str, b: str) -> i64 {
    let marker = str.from_byte(192)
    if !str.contains(a,marker) && !str.contains(b,marker) { return str.cmp(a,b) }
    let left = syntax.decode(a)
    let right = syntax.decode(b)
    var n = left.len()
    if right.len() < n { n = right.len() }
    for i in 0..n {
        if left[i] != right[i] { return left[i]-right[i] }
    }
    left.len()-right.len()
}

fn binary(v: VM, op: str, x: str, y: str) -> str with fs.Read + fs.Write {
    if op == "cat" {
        return "s" + text(v, x) + text(v, y)
    }
    if op == "~" || op == "!~" {
        let h = find(v, text(v, x), text(v, y))
        return value.boolean((h.len() > 0) == (op == "~"))
    }
    let a = value.num(x)
    let b = value.num(y)
    if op == "+" {
        if !(a == a) {
            return "n" + str.to_lower(str.trim(value.raw(x)))
        }
        return value.number(a + b)
    }
    if op == "-" {
        return value.number(a - b)
    }
    if op == "*" {
        return value.number(a * b)
    }
    if op == "/" {
        if b == 0.0 {
            fail(v, "division by zero")
        }
        return value.number(a / b)
    }
    if op == "%" {
        if b == 0.0 {
            fail(v, "division by zero attempted in %")
        }
        return value.number(num.awk_mod(a, b))
    }
    if op == "^" {
        return value.number(value.power(a, b))
    }
    var cmp = 0
    if value.numeric(x) && value.numeric(y) {
        if !(a == a) || !(b == b) {
            return value.boolean(op == "!=")
        }
        if a < b {
            cmp = 0 - 1
        } else if a > b {
            cmp = 1
        }
    } else {
        cmp = compareText(text(v, x), text(v, y))
    }
    if op == "==" {
        return value.boolean(cmp == 0)
    }
    if op == "!=" {
        return value.boolean(cmp != 0)
    }
    if op == "<" {
        return value.boolean(cmp < 0)
    }
    if op == ">" {
        return value.boolean(cmp > 0)
    }
    if op == "<=" {
        return value.boolean(cmp <= 0)
    }
    value.boolean(cmp >= 0)
}

fn eval(mut v: VM, p: Program, i: i64) -> str with fs.Read + fs.Write {
    if i == 0 || v.flow != "" {
        return ""
    }
    let op = p.ops.get(i)
    let a = p.a[i]
    let b = p.b[i]
    let c = p.c[i]
    let ch = str.byte_at(op, 0)
    if ch == 35 {
        return "n" + value.raw(op)
    }
    if ch == 34 {
        return "s" + value.raw(op)
    }
    if ch == 64 || ch == 91 || op == "$" {
        let k = address(mut v, p, i)
        if op == "$" && str.parse_i64_or(value.raw(k), 0) > count(v, "NF") {
            return ""
        }
        return v.vars.get(k)
    }
    if ch == 82 {
        return binary(v, "~", v.vars.get("$0"), "s" + value.raw(op))
    }
    if ch == 33 && op != "!~" && op != "!=" {
        return call(mut v, p, value.raw(op), a)
    }
    if op == "block" {
        var j = a
        while j != 0 && v.flow == "" {
            eval(mut v, p, j)
            j = p.link[j]
        }
        return ""
    }
    if op == "print" || op == "printf" {
        output(mut v, p, i)
        return ""
    }
    if op == "if" || op == "?" {
        if value.truth(eval(mut v, p, a)) {
            return eval(mut v, p, b)
        }
        return eval(mut v, p, c)
    }
    if op == "for" || op == "while" || op == "do" {
        loops(mut v, p, i)
        return ""
    }
    if op == "return" {
        v.result = str.from_i64(a)
        v.flow = "return"
        return ""
    }
    if syntax.member(op, "exit next nextfile continue break") {
        let r = eval(mut v, p, a)
        if op == "exit" && a != 0 {
            v.status = value.intv(r) & 255
        }
        v.result = r
        v.flow = op
        return ""
    }
    if op == "delete" {
        let t = p.ops.get(a)
        let array = name(v, value.raw(t))
        if str.starts_with(t, "[") {
            let key = keys(mut v, p, p.a[a])
            remove_key(mut v, array, prefix(array) + key)
        } else {
            clear(mut v, array)
        }
        return ""
    }
    if op == "getline" {
        var k = "$0"
        var array = ""
        var idx = ""
        if str.starts_with(p.ops.get(a), "[") {
            array = name(v, value.raw(p.ops.get(a)))
            idx = keys(mut v, p, p.a[a])
        } else if a != 0 {
            k = address(mut v, p, a)
        }
        var line = ""
        if b == 0 {
            line = readmain(mut v, p)
        } else {
            let arg = eval(mut v, p, b)
            let path = text(v, arg)
            if path == "" {
                fail(v, "null file name in print or getline")
            }
            if !v.stream.contains(path) || v.stream.get(path) == "w" {
                var data = ""
                if path == "-" || path == "/dev/stdin" {
                    if v.file == 1 && v.opened && v.pos < v.data.len() {
                        data = v.data.slice_str(v.pos, v.data.len() - v.pos)
                        v.pos = v.data.len()
                    } else {
                        data = stdin()
                    }
                } else {
                    if !fs.exists(path) || fs.is_dir(path) {
                        return "n-1"
                    }
                    data = syntax.encode(fs.read_bytes(path))
                }
                v.stream.set(path, "0")
                v.stream.set("data:" + path, data)
            }
            let data = v.stream.get("data:" + path)
            var pos = str.parse_i64_or(v.stream.get(path), 0)
            if !v.posix && record.length(get(v, "RS"), v.utf) > 1 {
                validate(v, get(v, "RS"))
            }
            if pos < str.len(data) {
                line = record.next_record(data, mut pos, get(v, "RS"), v.posix, v.utf)
                v.stream.set(path, str.from_i64(pos))
            }
        }
        if line == "" {
            return "n0"
        }
        if array != "" {
            insert(mut v, array, idx, line)
        } else {
            store(mut v, k, line)
        }
        return "n1"
    }
    if op == "|" {
        let arg = eval(mut v, p, a)
        let cmd = text(v, arg)
        if cmd == "" {
            fail(v, "null file name in print or getline")
        }
        let job = "pipe:" + cmd
        if !v.stream.contains(job) {
            var status = 0
            if v.safe { fail(v, "cmd | getline is unsafe") }
            let out = streams.read_pipe(cmd, mut status)
            v.stream.set("data:" + job, out)
            v.stream.set(job, "0")
            v.stream.set("status:" + cmd, value.integer(status))
        }
        let data = v.stream.get("data:" + job)
        var pos = str.parse_i64_or(v.stream.get(job), 0)
        if pos >= str.len(data) {
            return "n0"
        }
        let line = record.next_record(data, mut pos, get(v, "RS"), v.posix, v.utf)
        v.stream.set(job, str.from_i64(pos))
        if line == "" {
            return "n0"
        }
        if p.a[b] == 0 {
            load(mut v, value.raw(line))
        } else {
            let key = address(mut v, p, p.a[b])
            store(mut v, key, value.input(value.raw(line)))
        }
        return "n1"
    }
    if op == "in" {
        let array = name(v, value.raw(p.ops.get(b)))
        var key = ""
        if p.ops.get(a) == "group" {
            key = keys(mut v, p, p.a[a])
        } else {
            let x = eval(mut v, p, a)
            key = text(v, x)
        }
        return value.boolean(v.vars.contains(prefix(array) + key))
    }
    if syntax.precedence(op) == 1 && str.starts_with(p.ops.get(a), "[") {
        let array = name(v, value.raw(p.ops.get(a)))
        let key = keys(mut v, p, p.a[a])
        var y = eval(mut v, p, b)
        if v.flow != "" {
            return ""
        }
        if op != "=" {
            y = binary(v, str.slice(op, 0, 1), v.vars.get(prefix(array) + key), y)
        }
        insert(mut v, array, key, y)
        return y
    }
    if syntax.precedence(op) == 1 {
        let k = address(mut v, p, a)
        var y = eval(mut v, p, b)
        if v.flow != "" {
            return ""
        }
        if op != "=" {
            var old = v.vars.get(k)
            if str.starts_with(k, "$") && str.parse_i64_or(value.raw(k), 0) > count(v, "NF") {
                old = ""
            }
            y = binary(v, str.slice(op, 0, 1), old, y)
        }
        store(mut v, k, y)
        return y
    }
    if syntax.member(op, "++ -- u++ u--") {
        let k = address(mut v, p, a)
        let old = value.num(v.vars.get(k))
        var d = 1.0
        if str.ends_with(op, "--") {
            d = 0.0 - 1.0
        }
        let fresh = value.number(old + d)
        store(mut v, k, fresh)
        if ch == 117 {
            return fresh
        }
        return value.number(old)
    }
    let x = eval(mut v, p, a)
    if op == "group" {
        return x
    }
    if op == "u!" {
        return value.boolean(!value.truth(x))
    }
    if op == "u-" {
        let z = value.num(x)
        if !(z == z) {
            if str.parse_f64_bits(value.raw(x)) < 0 {
                return "nnan"
            }
            return "n-nan"
        }
        return value.number((0.0 - 1.0) * z)
    }
    if op == "u+" {
        return value.number(value.num(x))
    }
    if op == "&&" {
        return value.boolean(value.truth(x) && value.truth(eval(mut v, p, b)))
    }
    if op == "||" {
        return value.boolean(value.truth(x) || value.truth(eval(mut v, p, b)))
    }
    var y = ""
    if op == "~" || op == "!~" {
        y = "s" + pattern(mut v, p, b)
    } else {
        y = eval(mut v, p, b)
    }
    binary(v, op, x, y)
}

// Tag 0 is uninitialized, 1 is a pure double; other tags pack the
// length and arena offset of a tagged string (including numeric input).
fn put(mut r: Registers, i: i64, s: str) {
    r.numbers[i] = value.num(s)
    if s == "" { r.tags[i] = 0; return }
    // Keep the original NaN spelling: Grace's f64 printer loses its sign.
    if str.byte_at(s,0) == 110 && r.numbers[i] == r.numbers[i] { r.tags[i] = 1; return }
    r.tags[i] = (str.len(s) << 32) | r.arena.len()
    r.arena.push_str(s)
}
fn boxed(r: Registers, i: i64) -> str {
    let k = r.tags[i]
    if k == 0 { return "" }
    if k == 1 { return value.number(r.numbers[i]) }
    r.arena.slice_str(k & 4294967295,k >> 32)
}
fn truth(r: Registers, i: i64) -> bool {
    let k = r.tags[i]
    if k > 1 && r.arena[k & 4294967295] == 115 { return (k >> 32) > 1 }
    !(r.numbers[i] == 0.0)
}
fn appendRange(mut out: Bytes,t: Bytes,start: i64,n: i64) {
    if n <= 0 { return }
    let pos = out.len()
    out.reserve(n); out.set_len(pos+n); out.copy_from(pos,t,start,n)
}
fn sweep(mut r: Registers) {
    let tail = r.tail; let origin = tail & 4294967295
    r.tail = 0
    var live = Bytes.new()
    var longest = 0
    if tail > 1 {
        for tag in r.tags {
            if tag > 1 && (tag & 4294967295) == origin && (tag >> 32) > longest { longest = tag >> 32 }
        }
        if longest > 0 { appendRange(mut live,r.arena,origin,longest) }
    }
    for i in 0..r.tags.len() {
        let k = r.tags[i]
        if k > 1 {
            let n = k >> 32
            let start = k & 4294967295
            if start == origin && longest > 0 { r.tags[i] = n << 32; continue }
            r.tags[i] = (n << 32) | live.len()
            appendRange(mut live,r.arena,start,n)
        }
    }
    r.arena.clear()
    if longest > 0 {
        if longest != (tail >> 32) { r.tailChars = 0-1 }
        r.tail = longest << 32; r.room = 2*longest
        r.arena.reserve(r.room); r.arena.set_len(r.room)
        r.arena.copy_from(0,live,0,longest)
        for i in 0..r.tags.len() {
            let k = r.tags[i]
            if k > 1 && (k & 4294967295) != 0 { r.tags[i] = k+longest }
        }
    }
    appendRange(mut r.arena,live,longest,live.len()-longest)
    r.threshold = 65536 + r.arena.len()*2
}
fn single(s: str) -> i64 {
    if str.len(s) == 1 { return str.byte_at(s,0) }
    0-1
}
fn controls(mut v: VM) {
    v.rsByte = single(get(v,"RS")); v.fsByte = single(get(v,"FS"))
    put(mut v.regs,v.row+129,v.vars.get("FS"))
    v.normalOutput = get(v,"OFS") == " " && get(v,"ORS") == "\n"
    v.nr = count(v,"NR"); v.fnr = count(v,"FNR")
    v.advanced = false; v.buffered = false
}
fn fetch(mut v: VM,p: Program) {
    controls(mut v)
    for j in v.code.globals { put(mut v.regs,j,v.vars.get(value.raw(p.ops.get(j)))) }
}
fn syncRow(mut v: VM) with fs.Read + fs.Write {
    ensureFields(mut v,128)
    if v.advanced {
        seti(mut v,"NR",v.nr); seti(mut v,"FNR",v.fnr); v.advanced = false
    }
    if v.buffered {
        for j in 0..(v.nf+1) { v.vars.set(field(j),boxed(v.regs,v.row+j)) }
        seti(mut v,"NF",v.nf); v.buffered = false
    }
}
fn commit(mut v: VM,p: Program) with fs.Read + fs.Write {
    v.splitOwner = 0
    if v.pendingMatch {
        seti(mut v,"RSTART",v.matchAt); seti(mut v,"RLENGTH",v.matchSize); v.pendingMatch = false
    }
    syncRow(mut v)
    if v.used > 0 {
        v.backed = true
        for i in 0..v.used {
            let j = v.firstPair+2*i
            let owner = v.ownersByKey[i]; v.counts[owner] = 0
            let name = value.raw(p.ops.get(owner))
            insert(mut v,name,text(v,boxed(v.regs,j)),boxed(v.regs,j+1))
            v.regs.tags[j] = 0; v.regs.tags[j+1] = 0
        }
        for i in 0..v.heads.len() { v.heads[i] = 0 }
        v.used = 0
    }
    for j in v.code.globals { v.vars.set(value.raw(p.ops.get(j)),boxed(v.regs,j)) }
}
fn vacant(v: VM,h: i64) -> i64 {
    let mask = v.heads.len()-1
    var b = h & mask
    while v.heads[b] != 0 { b = (b+1) & mask }
    b
}
fn addPair(mut v: VM,owner: i64,h: i64) -> i64 {
    if v.used*3 >= v.heads.len()*2 {
        let n = v.heads.len()
        for i in 0..n { v.heads[i] = 0; v.heads.push(0) }
        for i in 0..v.used {
            let b = vacant(v,v.hashes[i]); v.heads[b] = i+1
        }
    }
    let i = v.used; v.used += 1
    v.counts[owner] = v.counts[owner]+1
    let b = vacant(v,h); v.heads[b] = i+1
    if i == v.hashes.len() { v.hashes.push(h); v.ownersByKey.push(owner) }
    else { v.hashes[i] = h; v.ownersByKey[i] = owner }
    let j = v.firstPair+2*i
    grow(mut v.regs,j+2)
    j
}
fn stackSpace(mut v: VM,end: i64) {
    if end <= v.firstPair { return }
    let next = end+64
    grow(mut v.regs,next+2*v.used)
    var j = 2*v.used
    while j > 0 {
        j -= 1; copySlot(mut v.regs,next+j,v.firstPair+j)
        v.regs.tags[v.firstPair+j] = 0
    }
    v.firstPair = next
}
// Integer keys can skip conversion. Canonicalize decimal strings too, so
// a[1] aliases a["1"] but not a["01"]. Other numbers go through CONVFMT.
fn element(mut v: VM,p: Program,owner: i64,key: i64,create: bool) -> i64 {
    var k = v.regs.tags[key]
    var n = v.regs.numbers[key]
    if k <= 1 {
        if k == 0 {
            k = (1 << 32) | v.regs.arena.len(); v.regs.arena.push(115)
        } else if n >= 9223372036854775808.0 || n < (0.0-9223372036854775808.0) || !(((n as i64) as f64) == n) {
            let s = text(v,boxed(v.regs,key))
            k = ((str.len(s)+1) << 32) | v.regs.arena.len()
            v.regs.arena.push(115); v.regs.arena.push_str(s)
            n = value.num("s" + s)
        }
    }
    let off = (k & 4294967295)+1
    let len = (k >> 32)-1
    if k > 1 && len > 0 {
        let c = v.regs.arena[off]
        if c == 45 || (c >= 48 && c <= 57) {
            if len <= 15 {
                var i = off
                if c == 45 { i += 1 }
                if i < off+len && (v.regs.arena[i] != 48 || len == 1) {
                    while i < off+len && v.regs.arena[i] >= 48 && v.regs.arena[i] <= 57 { i += 1 }
                    if i == off+len { k = 1 }
                }
            } else if n < 9223372036854775808.0 && n >= (0.0-9223372036854775808.0) && ((n as i64) as f64) == n {
                if str.from_i64(n as i64) == v.regs.arena.slice_str(off,len) { k = 1 }
            }
        }
    }
    var hash = n as i64
    if k > 1 { hash = v.regs.arena.slice_hash(off,len) }
    let h = hash ^ (owner*2654435761)
    let mask = v.heads.len()-1
    var bucket = h & mask
    while v.heads[bucket] > 0 {
        let i = v.heads[bucket]-1
        let j = v.firstPair+2*i
        if v.ownersByKey[i] == owner {
            let old = v.regs.tags[j]
            if k == 1 && old == 1 && n == v.regs.numbers[j] { return j+1 }
            if k > 1 && old > 1 && (old >> 32) == len+1 && v.regs.arena.slice_eq(off,len,v.regs.arena,(old & 4294967295)+1) { return j+1 }
        }
        bucket = (bucket+1) & mask
    }
    if !create {
        if v.backed {
            let name = value.raw(p.ops.get(owner))
            if v.vars.contains(prefix(name) + text(v,boxed(v.regs,key))) { return 1 }
        }
        return 0
    }
    let j = addPair(mut v,owner,h)
    v.regs.tags[j] = k; v.regs.numbers[j] = n
    if !v.backed {
        v.regs.tags[j+1] = 0; v.regs.numbers[j+1] = 0.0; return j+1
    }
    let name = value.raw(p.ops.get(owner))
    let address = prefix(name) + text(v,boxed(v.regs,j))
    put(mut v.regs,j+1,v.vars.get(address))
    j+1
}
fn grow(mut r: Registers, end: i64) {
    while r.tags.len() < end { r.tags.push(0); r.numbers.push(0.0) }
}
// Materialize only the current parameter bindings for dictionary operations.
fn bridge(mut v: VM,p: Program,node: i64,id: i64,base: i64) -> str with fs.Read + fs.Write {
    if id == 0 { return eval(mut v,p,node) }
    var param = p.a[id]; var j = base
    v.depth = 1
    while param != 0 {
        let s = p.ops.get(param)
        v.aliases.set("1:" + s,":slot:" + s)
        v.vars.set(":slot:" + s,boxed(v.regs,j))
        j += 1; param = p.link[param]
    }
    let result = eval(mut v,p,node)
    param = p.a[id]; j = base
    while param != 0 {
        let s = p.ops.get(param)
        put(mut v.regs,j,v.vars.get(":slot:" + s))
        v.aliases.set("1:" + s,s)
        j += 1; param = p.link[param]
    }
    v.depth = 0
    result
}
fn charCount(t: Bytes,start: i64,end: i64,utf: bool) -> i64 {
    var i = start; var chars = 0
    while i < end {
        let c = t[i]; chars += 1; i += 1
        if c == 192 { i += 1; continue }
        if c < 194 || !utf || c > 244 { continue }
        var more = 1
        if c >= 224 { more = 2 }
        if c >= 240 { more = 3 }
        if i+more > end { continue }
        let second = t[i]
        if (c == 224 && second < 160) || (c == 237 && second >= 160) || (c == 240 && second < 144) || (c == 244 && second >= 144) { continue }
        var j = 0
        while j < more && t[i+j] >= 128 && t[i+j] < 192 { j += 1 }
        if j == more { i += j }
    }
    chars
}
fn spanLength(v: VM,j: i64) -> i64 {
    let k = v.regs.tags[j]
    if k == 0 { return 0 }
    if k == v.regs.tail && v.regs.tailChars >= 0 { return v.regs.tailChars }
    if k > 1 && v.regs.arena[k & 4294967295] != 110 {
        let start = k & 4294967295
        return charCount(v.regs.arena,start+1,start+(k >> 32),v.utf)
    }
    let n = v.regs.numbers[j]
    if n >= 0.0 && n < 9223372036854775808.0 && ((n as i64) as f64) == n {
        var x = n as i64; var digits = 1
        while x >= 10 { digits += 1; x = x/10 }
        return digits
    }
    record.length(text(v,boxed(v.regs,j)),v.utf)
}
fn appendText(mut v: VM,j: i64) {
    let k = v.regs.tags[j]
    if k == 0 { return }
    if k == 1 || v.regs.arena[k & 4294967295] == 110 {
        let n = v.regs.numbers[j]
        if n >= 0.0 && n < 9223372036854775808.0 && ((n as i64) as f64) == n {
            var x = n as i64
            var first = v.regs.arena.len()
            while x >= 10 { v.regs.arena.push(48+x%10); x = x/10 }
            v.regs.arena.push(48+x)
            var end = v.regs.arena.len()-1
            while first < end {
                let c = v.regs.arena[first]; v.regs.arena[first] = v.regs.arena[end]; v.regs.arena[end] = c
                first += 1; end -= 1
            }
        } else { v.regs.arena.push_str(text(v,boxed(v.regs,j))) }
        return
    }
    let start = k & 4294967295
    appendRange(mut v.regs.arena,v.regs.arena,start+1,(k >> 32)-1)
}
// Preserve the original spelling for print, comparison and array keys.
// Plain integer input and nonnumeric prefixes require no temporary string.
fn numericSpace(c: i64) -> bool { c == 32 || (c >= 9 && c <= 13) }
fn inputSpan(mut r: Registers,d: i64,t: Bytes,start: i64,end: i64) {
    let off = r.arena.len()
    r.arena.push(115)
    appendRange(mut r.arena,t,start,end-start)
    r.tags[d] = ((end-start+1) << 32) | off; r.numbers[d] = 0.0
    if end <= start { return }
    var i = start
    while i < end && numericSpace(t[i]) { i += 1 }
    if i == end || t[i] > 57 { return }
    var negative = false
    if t[i] == 45 || t[i] == 43 { negative = t[i] == 45; i += 1 }
    let digits = i
    var n = 0
    while i < end && t[i] >= 48 && t[i] <= 57 && i-digits < 15 {
        n = 10*n+t[i]-48; i += 1
    }
    if i == digits || (i < end && (t[i] == 46 || t[i] == 69 || t[i] == 101 || (t[i] >= 48 && t[i] <= 57))) {
        decimalSpan(mut r,d,t,start,end,off); return
    }
    r.numbers[d] = n as f64
    if negative { r.numbers[d] = (0.0-1.0)*(n as f64) }
    while i < end && numericSpace(t[i]) { i += 1 }
    if i == end { r.arena[off] = 100 }
}
fn decimalSpan(mut r: Registers,d: i64,t: Bytes,start: i64,end: i64,off: i64) {
    var i = start
    while i < end && numericSpace(t[i]) { i += 1 }
    let first = i
    if i < end && (t[i] == 45 || t[i] == 43) { i += 1 }
    let digits = i
    while i < end && t[i] >= 48 && t[i] <= 57 { i += 1 }
    var valid = i > digits
    if i < end && t[i] == 46 {
        i += 1; let dot = i
        while i < end && t[i] >= 48 && t[i] <= 57 { i += 1 }
        if i > dot { valid = true }
    }
    if !valid {
        if digits != first && digits+3 <= end && ((t[digits] | 32) == 105 || (t[digits] | 32) == 110) {
            let s = t.slice_str(start,end-start); put(mut r,d,value.input(s))
        }
        return
    }
    if i < end && (t[i] | 32) == 101 {
        var j = i+1
        if j < end && (t[j] == 45 || t[j] == 43) { j += 1 }
        let exp = j
        while j < end && t[j] >= 48 && t[j] <= 57 { j += 1 }
        if j > exp { i = j }
    }
    let s = t.slice_str(first,i-first)
    r.numbers[d] = str.parse_f64_or(s,0.0)
    while i < end && numericSpace(t[i]) { i += 1 }
    if i == end { r.arena[off] = 100 }
}
fn whitespace(c: i64) -> bool { c == 32 || c == 9 || c == 10 }
fn loadSpan(mut v: VM,t: Bytes,start: i64,end: i64) with fs.Read + fs.Write {
    inputSpan(mut v.regs,v.row,t,start,end)
    v.nf = 0; v.cursor = 0; v.buffered = true
}
// Cursor is relative to the current row so arena compaction cannot invalidate
// it. Scan only as far as the requested field. NF forces completion.
fn ensureFields(mut v: VM,want: i64) with fs.Read + fs.Write {
    if !v.buffered || v.cursor < 0 || want <= v.nf { return }
    let tag = v.regs.tags[v.row]; let start = (tag & 4294967295)+1
    let end = start+(tag >> 32)-1; let sep = v.fsByte
    var i = start+v.cursor
    if sep < 0 {
        let key = asText(mut v,v.row+129)
        let at = (key & 4294967295)+1; let n = (key >> 32)-1
        if charCount(v.regs.arena,at,at+n,v.utf) > 1 {
            let err = matcher.search(mut v.patterns,v.regs.arena,start,end-start,at,n,v.utf,true)
            if err != "" { fail(v,err) }
            if v.patterns.spans.len() < 254 {
                var cut = 0
                while i < end || (i == end && i > start) {
                    var last = end; var next = end+1
                    if cut < v.patterns.spans.len() {
                        last = start+v.patterns.spans[cut]; next = start+v.patterns.spans[cut+1]; cut += 2
                    }
                    v.nf += 1; inputSpan(mut v.regs,v.row+v.nf,v.regs.arena,i,last); i = next
                }
                v.cursor = 0-1; return
            }
        }
        v.buffered = false; load(mut v,v.regs.arena.slice_str(start,end-start)); return
    }
    while i < end && v.nf < 128 && v.nf < want {
        if sep == 32 {
            while i < end && whitespace(v.regs.arena[i]) { i += 1 }
            if i == end { break }
        }
        let a = i
        if sep == 32 { while i < end && !whitespace(v.regs.arena[i]) { i += 1 } }
        else { while i < end && v.regs.arena[i] != sep { i += 1 } }
        v.nf += 1
        inputSpan(mut v.regs,v.row+v.nf,v.regs.arena,a,i)
        if i < end {
            i += 1
            if sep != 32 && i == end && v.nf < 128 {
                v.nf += 1; inputSpan(mut v.regs,v.row+v.nf,v.regs.arena,i,i)
            }
        }
    }
    v.cursor = i-start
    if i == end { v.cursor = 0-1 }
    if v.nf >= 128 {
        v.buffered = false; load(mut v,v.regs.arena.slice_str(start,end-start))
    }
}
fn advanceInput(mut v: VM,p: Program,dest: i64) -> bool with fs.Read + fs.Write {
    while v.pos >= v.data.len() {
        if v.fromStdin && fillStdin(mut v,v.rsByte) { break }
        if v.opened && v.file >= count(v,"ARGC") { return false }
        syncRow(mut v)
        let more = nextfile(mut v,p)
        controls(mut v)
        if !more { return false }
    }
    if v.rsByte < 0 {
        commit(mut v,p)
        let rec = readmain(mut v,p)
        fetch(mut v,p)
        if rec == "" { return false }
        if dest == 0 { load(mut v,value.raw(rec)) } else { put(mut v.regs,dest,rec) }
        return true
    }
    let start = v.pos
    var end = v.data.find_byte(v.rsByte,start)
    if end < 0 { end = v.data.len() }
    v.pos = end+1
    if v.nr < 9223372036854775807 { v.nr += 1 }
    if v.fnr < 9223372036854775807 { v.fnr += 1 }
    v.advanced = true
    if dest == 0 { loadSpan(mut v,v.data,start,end) } else { inputSpan(mut v.regs,dest,v.data,start,end) }
    true
}
fn copySlot(mut r: Registers,d: i64,x: i64) {
    r.numbers[d] = r.numbers[x]; r.tags[d] = r.tags[x]
}
fn writeField(mut v: VM,k: i64,x: i64) with fs.Read + fs.Write {
    ensureFields(mut v,128)
    if !v.buffered || k == 0 || k > 127 || !v.normalOutput {
        syncRow(mut v); store(mut v,field(k),boxed(v.regs,x)); return
    }
    while v.nf < k {
        v.nf += 1; put(mut v.regs,v.row+v.nf,"s")
    }
    copySlot(mut v.regs,v.row+k,x)
    let off = v.regs.arena.len()
    v.regs.arena.push(115)
    for i in 1..(v.nf+1) {
        if i > 1 { v.regs.arena.push(32) }
        appendText(mut v,v.row+i)
    }
    v.regs.tags[v.row] = ((v.regs.arena.len()-off) << 32) | off
    v.regs.numbers[v.row] = v.regs.numbers[v.row+1]
}
fn plainPrint(v: VM,top: i64,n: i64,mut out: Bytes) -> bool {
    if !v.normalOutput { return false }
    var first = top; var size = n
    if n == 0 {
        if !v.buffered { return false }
        first = v.row; size = 1
    }
    for i in 0..size {
        let k = v.regs.tags[first+i]
        if k == 1 {
            let f = v.regs.numbers[first+i]
            if !(f >= 0.0 && f < 9223372036854775808.0 && ((f as i64) as f64) == f) { return false }
        } else if k > 1 && v.regs.arena[k & 4294967295] == 110 { return false }
    }
    for i in 0..size {
        if i > 0 { out.push(32) }
        let k = v.regs.tags[first+i]
        let start = k & 4294967295
        if k > 1 { appendRange(mut out,v.regs.arena,start+1,(k >> 32)-1) }
        if k == 1 {
            var a = out.len(); var number = v.regs.numbers[first+i] as i64
            while number >= 10 { out.push(48+number%10); number = number/10 }
            out.push(48+number); var b = out.len()-1
            while a < b {
                let c = out[a]; out[a] = out[b]; out[b] = c; a += 1; b -= 1
            }
        }
    }
    out.push(10); true
}
fn tableMatch(mut v: VM,kind: i64,node: i64,repl: i64) -> i64 with fs.Read + fs.Write {
    let tag = v.regs.tags[v.row]
    let start = (tag & 4294967295)+1
    let end = start+(tag >> 32)-1
    var at = start; var hi = start; var hits = 0
    let out = v.regs.arena.len()
    let replacement = v.regs.tags[repl]
    let pos = replacement & 4294967295
    while at < end {
        let lo = regex.byteFind(v.code.tables,v.code.offsets[node],v.regs.arena,at,end,mut hi)
        if lo < 0 { break }
        if kind == 49 { return 1 }
        hits += 1
        for j in at..lo { let byte = v.regs.arena[j]; v.regs.arena.push(byte) }
        for j in 1..(replacement >> 32) {
            let c = v.regs.arena[pos+j]
            if c == 38 { for q in lo..hi { let byte = v.regs.arena[q]; v.regs.arena.push(byte) } }
            else { v.regs.arena.push(c) }
        }
        at = hi
        if kind == 51 { break }
    }
    if hits > 0 {
        for j in at..end { let byte = v.regs.arena[j]; v.regs.arena.push(byte) }
        let last = v.regs.arena.len()
        v.regs.arena.reserve(4*(last-out)+512)
        loadSpan(mut v,v.regs.arena,out,last)
        if v.buffered {
            let marker = v.regs.tags[v.row] & 4294967295
            v.regs.arena[marker] = 115
        }
    }
    hits
}
fn stringOp(mut v: VM,kind: i64,d: i64,top: i64,argc: i64) {
    let src = v.regs.tags[top]; let arg = v.regs.tags[top+1]
    let off = (src & 4294967295)+1
    let n = (src >> 32)-1
    if kind == 52 {
        var result = 0
        if src > 1 && arg > 1 {
            let needle = (arg & 4294967295)+1
            let size = (arg >> 32)-1
            var j = 0
            while j+size <= n {
                if v.regs.arena.slice_eq(off+j,size,v.regs.arena,needle) {
                    result = charCount(v.regs.arena,off,off+j,v.utf)+1; break
                }
                j += 1
            }
        } else {
            let s = text(v,boxed(v.regs,top))
            let pos = str.find(s,text(v,boxed(v.regs,top+1)))
            if pos >= 0 { result = 1+record.length(str.slice(s,0,pos),v.utf) }
        }
        v.regs.tags[d] = 1; v.regs.numbers[d] = result as f64; return
    }
    var first = num.trunc(v.regs.numbers[top+1])
    var size = 9223372036854775807
    if argc > 2 { size = num.trunc(v.regs.numbers[top+2]) }
    if first < 1 { first = 1 }
    if size < 0 { size = 0 }
    if src > 1 {
        var start = off; var last = off
        while last < off+n && (first > 1 || size > 0) {
            let c = v.regs.arena[last]
            if c == 192 { last += 2 }
            else if c >= 194 && v.utf { last += regex.width(regex.scalar(v.regs.arena,last,off+n)) }
            else { last += 1 }
            if first > 1 { first -= 1; start = last } else { size -= 1 }
        }
        inputSpan(mut v.regs,d,v.regs.arena,start,last)
        let marker = v.regs.tags[d] & 4294967295
        v.regs.arena[marker] = 115
    } else {
        let s = text(v,boxed(v.regs,top))
        put(mut v.regs,d,"s" + record.substr(s,first,size,v.utf))
    }
}
// Split assigns consecutive integer keys. If the previous result is still
// the cache tail, unlink those entries in reverse order instead of materializing
// an array just to delete it. Intervening insertions take the general clear.
fn splitParts(mut v: VM,p: Program,owner: i64,src: i64,sep: i64) -> i64 with fs.Read + fs.Write {
    var tag = v.regs.tags[src]
    if tag < 2 {
        let off = v.regs.arena.len()
        v.regs.arena.push(115); appendText(mut v,src)
        tag = ((v.regs.arena.len()-off) << 32) | off
    }
    let start = (tag & 4294967295)+1
    let end = start+(tag >> 32)-1
    var tail = v.splitOwner == owner
    if tail && v.used != v.splitEnd {
        for j in v.splitEnd..v.used { if v.ownersByKey[j] != owner { tail = false } }
    }
    if tail {
        while v.used > v.splitBase {
            v.used -= 1
            let mask = v.heads.len()-1
            var bucket = v.hashes[v.used] & mask
            while v.heads[bucket] != v.used+1 { bucket = (bucket+1) & mask }
            v.heads[bucket] = 0
            v.regs.tags[v.firstPair+2*v.used] = 0; v.regs.tags[v.firstPair+2*v.used+1] = 0
        }
    } else {
        if v.counts[owner] != 0 {
            // Stable compaction preserves insertion order for other arrays.
            var dst = 0
            for b in 0..v.heads.len() { v.heads[b] = 0 }
            for srcIndex in 0..v.used {
                let other = v.ownersByKey[srcIndex]
                if other == owner { continue }
                let h = v.hashes[srcIndex]; let b = vacant(v,h)
                v.heads[b] = dst+1; v.hashes[dst] = h; v.ownersByKey[dst] = other
                let from = v.firstPair+2*srcIndex; let to = v.firstPair+2*dst
                copySlot(mut v.regs,to,from); copySlot(mut v.regs,to+1,from+1); dst += 1
            }
            for j in dst..v.used { v.regs.tags[v.firstPair+2*j] = 0; v.regs.tags[v.firstPair+2*j+1] = 0 }
            v.used = dst
        }
        if v.backed { clear(mut v,value.raw(p.ops.get(owner))) }
    }
    v.counts[owner] = 0
    v.splitBase = v.used; v.splitOwner = owner
    var i = start; var parts = 0; var cut = 0
    while i < end || (sep != 32 && i == end && i > start) {
        if sep == 32 {
            while i < end && whitespace(v.regs.arena[i]) { i += 1 }
            if i == end { break }
        }
        let a = i
        var next = 0
        if sep == -1 {
            i = end; next = end+1
            if cut < v.patterns.spans.len() {
                i = start+v.patterns.spans[cut]; next = start+v.patterns.spans[cut+1]; cut += 2
            }
        } else if sep == 32 { while i < end && !whitespace(v.regs.arena[i]) { i += 1 } }
        else { while i < end && v.regs.arena[i] != sep { i += 1 } }
        parts += 1
        let j = addPair(mut v,owner,parts ^ (owner*2654435761))
        v.regs.tags[j] = 1; v.regs.numbers[j] = parts as f64
        inputSpan(mut v.regs,j+1,v.regs.arena,a,i)
        if sep == -1 { i = next } else { i += 1 }
    }
    v.splitEnd = v.used
    parts
}
fn asText(mut v: VM,j: i64) -> i64 {
    let k = v.regs.tags[j]
    if k > 1 && v.regs.arena[k & 4294967295] != 110 { return k }
    let off = v.regs.arena.len(); v.regs.arena.push(115); appendText(mut v,j)
    ((v.regs.arena.len()-off) << 32) | off
}
// Render string and integer conversions straight into the arena. The full
// formatter handles exotic flags, floats, bad formats and missing arguments.
fn formatSpan(mut v: VM,top: i64,count: i64,d: i64) -> bool {
    if count == 0 { return false }
    let fmtTag = asText(mut v,top)
    var i = (fmtTag & 4294967295)+1; let end = i+(fmtTag >> 32)-1
    let out = v.regs.arena.len(); v.regs.arena.push(115)
    var j = top
    while i < end {
        let c = v.regs.arena[i]; i += 1
        if c != 37 { v.regs.arena.push(c); continue }
        if i == end { return false }
        if v.regs.arena[i] == 37 { v.regs.arena.push(37); i += 1; continue }
        j += 1; if j >= top+count { return false }
        var pad = 32; var width = 0
        if v.regs.arena[i] == 48 { pad = 48 }
        while i < end && v.regs.arena[i] >= 48 && v.regs.arena[i] <= 57 {
            width = width*10+v.regs.arena[i]-48; i += 1
            if width > 1000000 { return false }
        }
        if i == end { return false }
        var precision = 0-1
        if v.regs.arena[i] == 46 {
            i += 1; precision = 0
            while i < end && v.regs.arena[i] >= 48 && v.regs.arena[i] <= 57 {
                precision = precision*10+v.regs.arena[i]-48; i += 1
                if precision > 15 { return false }
            }
            if i == end { return false }
        }
        let mode = v.regs.arena[i]; i += 1
        if mode == 102 || mode == 70 {
            let f = v.regs.numbers[j]
            if !(f > (0.0-1.0e38) && f < 1.0e38) || width != 0 { return false }
            if precision < 0 { precision = 6 }
            let digits = str.from_f64(f,precision); v.regs.arena.push_str(digits); continue
        }
        if precision >= 0 { return false }
        if mode == 115 {
            if width > 0 {
                let spaces = width-spanLength(v,j)
                for k in 0..spaces { v.regs.arena.push(32) }
            }
            appendText(mut v,j); continue
        }
        var radix = 10; var letter = 87
        if mode == 120 || mode == 88 { radix = 16; if mode == 88 { letter = 55 } }
        else if mode == 111 { radix = 8 }
        else if mode != 100 && mode != 105 && mode != 117 { return false }
        let f = v.regs.numbers[j]
        if !(f >= 0.0 && f < 9223372036854775808.0) { return false }
        var x = f as i64; var first = v.regs.arena.len()
        while true {
            let digit = x%radix
            if digit < 10 { v.regs.arena.push(48+digit) } else { v.regs.arena.push(letter+digit) }
            x = x/radix; if x == 0 { break }
        }
        while v.regs.arena.len()-first < width { v.regs.arena.push(pad) }
        var last = v.regs.arena.len()-1
        while first < last {
            let byte = v.regs.arena[first]; v.regs.arena[first] = v.regs.arena[last]; v.regs.arena[last] = byte
            first += 1; last -= 1
        }
    }
    let n = v.regs.arena.len()-out
    v.regs.tags[d] = (n << 32) | out; v.regs.numbers[d] = 0.0
    if n > 1 && v.regs.arena[out+1] <= 57 {
        decimalSpan(mut v.regs,d,v.regs.arena,out+1,out+n,out)
        // Grace emits an i64 store for a nested indexed expression here.
        let marker = v.regs.tags[d] & 4294967295
        v.regs.arena[marker] = 115
    }
    true
}
fn caseOp(mut v: VM,src: i64,d: i64,upper: bool) {
    let tag = asText(mut v,src)
    var i = (tag & 4294967295)+1; let end = i+(tag >> 32)-1
    let out = v.regs.arena.len(); v.regs.arena.push(115)
    while i < end {
        var c = v.regs.arena[i]
        if c < 128 || !v.utf {
            if upper && c >= 97 && c <= 122 { c -= 32 }
            if !upper && c >= 65 && c <= 90 { c += 32 }
            v.regs.arena.push(c); i += 1
        } else {
            let cp = regex.scalar(v.regs.arena,i,end); let w = regex.width(cp)
            if w == 1 { v.regs.arena.push(c) }
            else if upper { syntax.codepoint(mut v.regs.arena,casing.upper(cp)) }
            else { syntax.codepoint(mut v.regs.arena,casing.lower(cp)) }
            i += w
        }
    }
    v.regs.tags[d] = ((v.regs.arena.len()-out) << 32) | out
    v.regs.numbers[d] = v.regs.numbers[src]
}
fn position(mut v: VM,name: str,n: i64) {
    let d = v.code.slots.get_or(name,0)
    if d != 0 { v.regs.tags[d] = 1; v.regs.numbers[d] = n as f64 }
}
fn searchOp(mut v: VM,p: Program,op: i64,src: i64,pat: i64,owner: i64) -> i64 with fs.Read + fs.Write {
    let tag = asText(mut v,src); let key = asText(mut v,pat)
    let start = (tag & 4294967295)+1; let len = (tag >> 32)-1
    let at = (key & 4294967295)+1; let n = (key >> 32)-1
    if op == 313 && n == 1 { return splitParts(mut v,p,owner,src,v.regs.arena[at]) }
    if op >= 313 && n == 0 {
        v.patterns.spans.clear(); var j = 0
        while j < len {
            if v.regs.arena[start+j] == 192 { j += 2 }
            else if v.utf { j += regex.width(regex.scalar(v.regs.arena,start+j,start+len)) }
            else { j += 1 }
            if j < len { v.patterns.spans.push(j); v.patterns.spans.push(j) }
        }
    } else {
        let err = matcher.search(mut v.patterns,v.regs.arena,start,len,at,n,v.utf,op >= 313)
        if err != "" { fail(v,err) }
    }
    if op >= 313 { return splitParts(mut v,p,owner,src,-1) }
    let hit = v.patterns.spans.len() > 0
    if op == 312 {
        var loc = 0; var size = 0-1
        if hit {
            let lo = start+v.patterns.spans[0]
            loc = charCount(v.regs.arena,start,lo,v.utf)+1
            size = charCount(v.regs.arena,lo,start+v.patterns.spans[1],v.utf)
        }
        v.pendingMatch = true; v.matchAt = loc; v.matchSize = size
        position(mut v,"RSTART",loc); position(mut v,"RLENGTH",size); return loc
    }
    if hit == (op == 310) { return 1 }; 0
}
fn pureText(r: Registers,j: i64) -> bool {
    let tag = r.tags[j]
    tag > 1 && r.arena[tag & 4294967295] == 115
}
fn lexical(mut v: VM,x: i64,y: i64) -> i64 {
    var a = v.regs.arena.len(); appendText(mut v,x)
    let end = v.regs.arena.len()
    var b = end; appendText(mut v,y)
    let last = v.regs.arena.len()
    while a < end && b < last {
        var c = v.regs.arena[a]; a += 1
        var e = v.regs.arena[b]; b += 1
        if c == 192 && a < end { c = (v.regs.arena[a]-1)*192; a += 1 }
        if e == 192 && b < last { e = (v.regs.arena[b]-1)*192; b += 1 }
        if c != e { return c-e }
    }
    (end-a)-(last-b)
}
fn dispatch(mut v: VM,p: Program,root: i64) -> bool with fs.Read + fs.Write {
    var pc = v.code.entry[root]
    var base = v.stackBase; var top = base; var id = 0; var sp = 0
    while true {
        var op = v.code.words[pc]
        var d = v.code.words[pc+1]
        var x = v.code.words[pc+2]
        var y = v.code.words[pc+3]
        pc += 4
        if d < 0 { d = base-1-d }
        if x < 0 { x = base-1-x }
        if y < 0 { y = base-1-y }
        if op == 0 {
            if v.regs.arena.len() > v.regs.threshold { sweep(mut v.regs) }
            return truth(v.regs,d)
        }
        if op == 13 {
            v.regs.numbers[d] = v.regs.numbers[x]; v.regs.tags[d] = v.regs.tags[x]
            continue
        }
        if op == 14 {
            if d < pc && v.regs.arena.len() > v.regs.threshold { sweep(mut v.regs) }
            pc = d; continue
        }
        if op == 15 { if !truth(v.regs,x) { pc = d }; continue }
        if op == 326 {
            if !v.buffered { put(mut v.regs,v.row,v.vars.get("$0")) }
            let result = searchOp(mut v,p,310,v.row,x,0)
            v.regs.tags[d] = 1; v.regs.numbers[d] = result as f64; continue
        }
        if op == 325 { op = 313; x = v.row+129 }
        if op == 324 {
            top -= y
            if v.pipeNode != x {
                let cmd = value.raw(p.ops.get(p.b[x]))
                if cmd == "" { fail(v,"null file name in print or getline") }
                if v.safe { fail(v,"print | is unsafe") }
                var job = v.pipeid.get_or(cmd,-1)
                if job < 0 { job = v.jobs.len(); v.jobs.push(cmd); v.pipeid.insert(cmd,job) }
                if job != v.pipeOwner {
                    if v.pipeOwner >= 0 { v.fragments.push(v.pipeBuffer.to_str()); v.owners.push(v.pipeOwner); v.pipeBuffer.clear() }
                    v.pipeOwner = job
                }
                v.pipeNode = x
            }
            if plainPrint(v,top,y,mut v.pipeBuffer) { continue }
            if y == 0 { syncRow(mut v) }
            var vals = StrVec.with_capacity(y)
            for j in 0..y { vals.push(boxed(v.regs,top+j)) }
            render(mut v,p,x,p.a[x],vals); continue
        }
        if op == 323 {
            let found = element(mut v,p,x,y,false)
            v.regs.tags[d] = 1; v.regs.numbers[d] = 0.0
            if found > 0 { v.regs.numbers[d] = 1.0 }; continue
        }
        if op == 322 {
            var length = 0
            if v.buffered { length = spanLength(v,v.row) } else { length = record.length(get(v,"$0"),v.utf) }
            v.regs.tags[d] = 1; v.regs.numbers[d] = length as f64; continue
        }
        if op == 321 {
            var size = 0
            if v.backed {
                commit(mut v,p); size = v.arrays.get_or(value.raw(p.ops.get(x)),0)
            } else {
                size = v.counts[x]
            }
            v.regs.tags[d] = 1; v.regs.numbers[d] = size as f64; continue
        }
        if op == 318 {
            // Snapshot the key order on the argument stack. Mutations in
            // the body can resize or materialize the table without moving it.
            v.regs.tags[d] = 1; v.regs.numbers[d] = top as f64
            v.regs.tags[y] = 1; v.regs.numbers[y] = top as f64
            stackSpace(mut v,top+2)
            v.regs.tags[top] = 1; v.regs.numbers[top] = x as f64
            v.regs.tags[top+1] = 1; v.regs.numbers[top+1] = 0.0
            top += 2; v.regs.numbers[d] = top as f64
            if v.backed {
                commit(mut v,p)
                let name = value.raw(p.ops.get(x)); let pre = prefix(name)
                stackSpace(mut v,top+v.arrays.get_or(name,0))
                v.regs.numbers[top-1] = v.index.keys.len() as f64
                var j = v.index.first.get_or(name,-1)
                while j >= 0 {
                    let k = v.index.keys.get(j)
                    if v.vars.contains(k) && v.index.live.get_or(k,-1) == j {
                        put(mut v.regs,top,"s" + str.slice(k,str.len(pre),str.len(k))); top += 1
                    }
                    j = v.index.next[j]
                }
            } else {
                stackSpace(mut v,top+v.used)
                for j in 0..v.used {
                    if v.ownersByKey[j] != x { continue }
                    let key = v.firstPair+2*j
                    if pureText(v.regs,key) { copySlot(mut v.regs,top,key) }
                    else {
                        let off = v.regs.arena.len(); v.regs.arena.push(115); appendText(mut v,key)
                        v.regs.tags[top] = ((v.regs.arena.len()-off) << 32) | off
                        v.regs.numbers[top] = v.regs.numbers[key]
                    }
                    top += 1
                }
            }
            continue
        }
        if op == 319 {
            var j = v.regs.numbers[d] as i64
            while j < top {
                j += 1
                if v.backed {
                    let start = v.regs.numbers[y] as i64
                    let owner = v.regs.numbers[start] as i64
                    let k = prefix(value.raw(p.ops.get(owner))) + value.raw(boxed(v.regs,j-1))
                    let limit = v.regs.numbers[start+1] as i64
                    if !v.vars.contains(k) || (limit > 0 && v.index.live.get_or(k,-1) >= limit) { continue }
                }
                copySlot(mut v.regs,x,j-1); pc += 4; break
            }
            v.regs.numbers[d] = j as f64; continue
        }
        if op == 320 {
            let start = v.regs.numbers[d] as i64
            while top > start { top -= 1; v.regs.tags[top] = 0 }
            continue
        }
        if op == 317 {
            top -= y
            if formatSpan(mut v,top,y,d) { continue }
            var args = StrVec.with_capacity(y)
            for j in 0..y { args.push(boxed(v.regs,top+j)) }
            let result = fmt.format(args,get(v,"CONVFMT"),v.utf,v.output)
            put(mut v.regs,d,"s" + result); continue
        }
        if op == 315 || op == 316 {
            top -= y; caseOp(mut v,top,d,op == 316); continue
        }
        if op >= 310 {
            top -= 1
            let result = searchOp(mut v,p,op,top,x,y)
            v.regs.tags[d] = 1; v.regs.numbers[d] = result as f64; continue
        }
        if op >= 54 {
            let parts = splitParts(mut v,p,x,y,op-54)
            v.regs.tags[d] = 1; v.regs.numbers[d] = parts as f64; continue
        }
        if op == 52 || op == 53 {
            top -= y; stringOp(mut v,op,d,top,y); continue
        }
        if op >= 49 && op <= 51 {
            if v.buffered {
                let hits = tableMatch(mut v,op,x,y)
                v.regs.tags[d] = 1; v.regs.numbers[d] = hits as f64; continue
            }
            op = 18
        }
        if op == 18 {
            commit(mut v,p)
            v.backed = true
            let result = bridge(mut v,p,x,id,base)
            fetch(mut v,p)
            if v.flow != "" { return false }
            put(mut v.regs,d,result)
            continue
        }
        if op == 19 {
            if top >= v.firstPair { stackSpace(mut v,top+1) }
            v.regs.tags[top] = v.regs.tags[d]; v.regs.numbers[top] = v.regs.numbers[d]
            top += 1; continue
        }
        if op == 20 {
            if sp >= 400000 { fail(v,"function call nesting too deep") }
            while sp+4 > v.frames.len() { v.frames.push(0) }
            v.frames[sp] = pc; v.frames[sp+1] = base; v.frames[sp+2] = id; v.frames[sp+3] = d
            sp += 4; base = top-y; id = x; top = base+v.code.size[id]
            if top > v.firstPair { stackSpace(mut v,top) }
            var j = base+y
            while j < base+v.code.arity[id] {
                v.regs.tags[j] = 0; v.regs.numbers[j] = 0.0; j += 1
            }
            pc = v.code.entry[id]; continue
        }
        if op == 21 {
            sp -= 4; top = base; pc = v.frames[sp]; base = v.frames[sp+1]; id = v.frames[sp+2]
            let dest = v.frames[sp+3]
            v.regs.tags[dest] = v.regs.tags[d]; v.regs.numbers[dest] = v.regs.numbers[d]
            if v.regs.arena.len() > v.regs.threshold { sweep(mut v.regs) }
            continue
        }
        if op == 22 {
            top -= y
            if d == 0 && plainPrint(v,top,y,mut v.output) { drain(mut v); continue }
            if d != 0 && formatSpan(mut v,top,y,d) {
                let k = v.regs.tags[d]
                appendRange(mut v.output,v.regs.arena,(k & 4294967295)+1,(k >> 32)-1)
                drain(mut v); continue
            }
            if y == 0 { syncRow(mut v) }
            var vals = StrVec.with_capacity(y)
            for j in 0..y { vals.push(boxed(v.regs,top+j)) }
            render(mut v,p,x,p.a[x],vals); drain(mut v); continue
        }
        var also = 0
        if op >= 23 && op <= 34 {
            var key = d
            if op == 23 || op >= 31 { key = y }
            let j = element(mut v,p,x,key,true)
            if op == 23 || op == 24 {
                if op == 24 { v.regs.tags[j] = v.regs.tags[y]; v.regs.numbers[j] = v.regs.numbers[y] }
                v.regs.tags[d] = v.regs.tags[j]; v.regs.numbers[d] = v.regs.numbers[j]
                continue
            }
            if op >= 31 {
                let old = v.regs.numbers[j]
                var delta = 1.0
                if op == 32 || op == 34 { delta = 0.0-1.0 }
                v.regs.tags[j] = 1; v.regs.numbers[j] = old+delta
                v.regs.tags[d] = 1; v.regs.numbers[d] = old
                if op >= 33 { v.regs.numbers[d] = old+delta }
                continue
            }
            also = j; x = j; op -= 24
        }
        if op == 36 { if truth(v.regs,x) { pc = d }; continue }
        if op == 42 {
            // A tag names an immutable prefix. Only the newest length can
            // extend into the unused suffix; aliases retain their old length.
            let left = v.regs.tags[x]
            var start = v.regs.arena.len()
            let old = left >> 32
            var len = 0
            if left > 1 && left == v.regs.tail {
                appendText(mut v,y)
                let extra = v.regs.arena.len()-start
                if old+extra <= v.regs.room {
                    v.regs.arena.copy_from((left & 4294967295)+old,v.regs.arena,start,extra)
                    if extra > 0 && v.regs.tailChars >= 0 {
                        // A continuation can complete a previously malformed scalar.
                        if v.utf && (v.regs.arena[start] & 192) == 128 { v.regs.tailChars = 0-1 }
                        else { v.regs.tailChars += charCount(v.regs.arena,start,start+extra,v.utf) }
                    }
                    v.regs.arena.set_len(start)
                    len = old+extra; start = left & 4294967295
                    v.regs.tail = (len << 32) | start
                }
            }
            if len == 0 {
                start = v.regs.arena.len()
                v.regs.arena.push(115); appendText(mut v,x); appendText(mut v,y)
                len = v.regs.arena.len()-start
                if len >= 128 && (len >= v.regs.room || v.regs.tail == 0) {
                    v.regs.arena.reserve(len); v.regs.arena.set_len(start+2*len)
                    v.regs.tail = (len << 32) | start; v.regs.room = 2*len
                    v.regs.tailChars = charCount(v.regs.arena,start+1,start+len,v.utf)
                }
            }
            v.regs.tags[d] = (len << 32) | start
            v.regs.numbers[d] = 0.0
            if len > 1 {
                let c = v.regs.arena[start+1]
                if c <= 57 {
                    var pos = start+1; var number = 0
                    while pos < start+len && pos-start <= 15 && v.regs.arena[pos] >= 48 && v.regs.arena[pos] <= 57 {
                        number = number*10+v.regs.arena[pos]-48; pos += 1
                    }
                    if pos == start+len { v.regs.numbers[d] = number as f64 }
                    else {
                        decimalSpan(mut v.regs,d,v.regs.arena,start+1,start+len,start)
                        let marker = v.regs.tags[d] & 4294967295
                        v.regs.arena[marker] = 115
                    }
                }
            }
            continue
        }
        if op >= 43 {
            if op == 48 {
                let ok = advanceInput(mut v,p,x)
                v.regs.tags[d] = 1; v.regs.numbers[d] = 0.0
                if ok { v.regs.numbers[d] = 1.0 }
                continue
            }
            if op == 43 || op == 47 {
                var k = num.trunc(v.regs.numbers[x])
                if op == 47 { k = num.trunc(v.regs.numbers[d]) }
                if k < 0 || k > 1000000 { fail(v,"trying to access out of range field") }
                if op == 43 { ensureFields(mut v,k) }
                if op == 47 { writeField(mut v,k,x); copySlot(mut v.regs,d,x) }
                else if v.buffered {
                    if k > v.nf { copySlot(mut v.regs,d,0) }
                    else { copySlot(mut v.regs,d,v.row+k) }
                } else if k > count(v,"NF") { copySlot(mut v.regs,d,0) }
                else { put(mut v.regs,d,v.vars.get(field(k))) }
                continue
            }
            if op == 44 { ensureFields(mut v,128) }
            if op == 44 && !v.buffered { put(mut v.regs,d,v.vars.get("NF")); continue }
            if op == 45 && !v.advanced { put(mut v.regs,d,v.vars.get("NR")); continue }
            if op == 46 && !v.advanced { put(mut v.regs,d,v.vars.get("FNR")); continue }
            var n = v.nf
            if op == 45 { n = v.nr }
            if op == 46 { n = v.fnr }
            v.regs.tags[d] = 1; v.regs.numbers[d] = n as f64; continue
        }
        if op >= 35 {
            var n = v.regs.numbers[x]
            if op == 35 || op == 37 {
                n = 0.0; if truth(v.regs,x) == (op == 35) { n = 1.0 }
            } else if op == 39 { n = (0.0-1.0)*n }
            else if op == 40 {
                if n >= (0.0-9223372036854775808.0) && n < 9223372036854775808.0 { n = (n as i64) as f64 }
            }
            else if op == 41 { n = spanLength(v,x) as f64 }
            v.regs.tags[d] = 1; v.regs.numbers[d] = n
            continue
        }
        var a = v.regs.numbers[x]
        var b = v.regs.numbers[y]
        if op == 16 || op == 17 {
            v.regs.numbers[d] = a; v.regs.tags[d] = 1
            if op == 16 { v.regs.numbers[x] = a + 1.0 } else { v.regs.numbers[x] = a - 1.0 }
            v.regs.tags[x] = 1; continue
        }
        if op >= 7 && (pureText(v.regs,x) || pureText(v.regs,y)) {
            a = lexical(mut v,x,y) as f64; b = 0.0
        }
        if op == 1 && !(a == a) {
            let result = binary(v,v.code.ops.get(op),boxed(v.regs,x),boxed(v.regs,y))
            put(mut v.regs,d,result)
            if also != 0 { put(mut v.regs,also,result) }
            continue
        }
        var z = 0.0
        match op {
            1 => { z = a+b }, 2 => { z = a-b }, 3 => { z = a*b },
            4 => { if b == 0.0 { fail(v,"division by zero") }; z = a/b },
            5 => {
                if b == 0.0 { fail(v,"division by zero attempted in %") }
                let m = a as i64; let n = b as i64
                if n > 0 && (m as f64) == a && (n as f64) == b { z = (m%n) as f64 }
                else { z = num.awk_mod(a,b) }
            },
            6 => { z = value.power(a,b) },
            7 => { if a < b { z = 1.0 } }, 8 => { if a <= b { z = 1.0 } },
            9 => { if a > b { z = 1.0 } }, 10 => { if a >= b { z = 1.0 } },
            11 => { if a == b { z = 1.0 } }, _ => { if !(a == b) { z = 1.0 } }
        }
        v.regs.numbers[d] = z; v.regs.tags[d] = 1
        if also != 0 { v.regs.numbers[also] = z; v.regs.tags[also] = 1 }
    }
    false
}

fn rules(mut v: VM, p: Program, phase: i64) with fs.Read + fs.Write {
    for id in p.rules {
        if v.code.phase[id] == phase {
            var yes = p.a[id] == 0 || v.active[id] != 0
            if !yes {
                yes = dispatch(mut v,p,p.a[id])
            }
            if yes && p.b[id] != 0 {
                v.active[id] = 1
                if dispatch(mut v,p,p.b[id]) {
                    v.active[id] = 0
                }
            }
            if yes {
                dispatch(mut v,p,p.c[id])
            }
            if v.flow != "" {
                return
            }
        }
    }
}

pub fn run(p: Program, pre: StrVec, files: StrVec) -> i64 with fs.Read + fs.Write {
    var sink = Bytes.new()
    execute(p, pre, files, false, "", mut sink)
}

pub fn execute(p: Program, pre: StrVec, files: StrVec, memory: bool, input: str, mut sink: Bytes) -> i64 with fs.Read + fs.Write {
    let kinds = ir.analyze(p)
    let code = tape.compile(p,kinds)
    let base = p.ops.len()+code.regexes.len()+130
    var v = VM {
        splitOwner: 0, splitBase: 0, splitEnd: 0,
        row: base-130, buffered: false, cursor: -1, nf: 0, nr: 0, fnr: 0, rsByte: 10, fsByte: 32, normalOutput: true, advanced: false,
        kinds: kinds, frames: Vec.new(), firstPair: base+32, stackBase: base, used: 0, backed: false, pendingMatch: false, matchAt: 0, matchSize: 0,
        heads: Vec.zeroed(code.capacity), hashes: Vec.new(), ownersByKey: Vec.new(), counts: Vec.zeroed(p.ops.len()),
        code: code, patterns: matcher.init(),
        regs: Registers { numbers: Vec.zeroed(base+32), tags: Vec.zeroed(base+32), arena: Bytes.with_capacity(131072), threshold: 65536, tail: 0, room: 0, tailChars: -1 },
        serial: 0,
        vars: Dict.new(),
        arrays: StrMap.new(),
        index: array.new_index(),
        output: Bytes.with_capacity(8192), memory: memory, streamed: false,
        utf: record.utf8(p.posix),
        safe: p.safe,
        posix: p.posix,
        flow: "",
        status: 0,
        result: "",
        data: Bytes.from_str(input),
        pos: 0,
        file: 1,
        opened: memory, fromStdin: false,
        allowed: StrMap.new(),
        stream: Dict.new(),
        depth: 0,
        aliases: Dict.new(),
        active: Vec.zeroed(p.ops.len()),
        seed: 1,
        rng: builtins.rand_state(1),
        jobs: StrVec.new(), pipeBuffer: Bytes.new(), pipeOwner: -1, pipeNode: 0,
        pipeid: StrMap.new(),
        fragments: StrVec.new(),
        owners: Vec.new()
    }
    for j in 0..v.code.regexes.len() {
        put(mut v.regs,p.ops.len()+j,"s" + value.raw(p.ops.get(v.code.regexes[j])))
    }
    for i in v.code.literals {
        let s = p.ops.get(i)
        if str.starts_with(s,"#") { put(mut v.regs,i,"n" + value.raw(s)) }
        else { put(mut v.regs,i,"s" + value.raw(s)) }
    }
    v.vars.set("FS", "s ")
    v.vars.set("RS", "s\n")
    v.vars.set("OFS", "s ")
    v.vars.set("ORS", "s\n")
    v.vars.set("OFMT", "s%.6g")
    v.vars.set("CONVFMT", "s%.6g")
    v.vars.set("SUBSEP", "s" + str.from_byte(28))
    seti(mut v, "NR", 0)
    seti(mut v, "FNR", 0)
    seti(mut v, "NF", 0)
    seti(mut v, "RSTART", 0)
    seti(mut v, "RLENGTH", 0)
    seti(mut v, "ARGC", files.len() + 1)
    v.arrays.insert("ENVIRON", 0)
    insert(mut v, "ARGV", "0", "s" + sys.arg(0))
    for i in 0..files.len() {
        let path = files.get(i)
        insert(mut v, "ARGV", str.from_i64(i + 1), value.input(path))
        v.allowed.insert(path, 1)
    }
    for i in 0..pre.len() {
        let s = pre.get(i)
        if str.starts_with(s, "=") {
            var sep = value.raw(s)
            if sep == "t" && !p.posix {
                sep = "\t"
            }
            store(mut v, "FS", "s" + syntax.escapes(sep, true))
        } else {
            assign_arg(mut v, p, s)
        }
    }
    var read = false
    for id in p.rules {
        if p.ops.get(id) != "BEGIN" {
            read = true
        }
    }
    fetch(mut v,p)
    rules(mut v, p, 1)
    if v.flow == "next" || v.flow == "nextfile" {
        fail(v, v.flow + " is illegal inside a BEGIN rule")
    }
    while read && v.flow != "exit" {
        if !advanceInput(mut v,p,0) { break }
        rules(mut v, p, 0)
        if v.flow == "nextfile" {
            v.fromStdin = false; v.pos = v.data.len()
        }
        if v.flow != "exit" {
            v.flow = ""
        }
    }
    v.flow = ""
    rules(mut v, p, 2)
    if v.flow == "next" || v.flow == "nextfile" {
        fail(v, v.flow + " is illegal inside an END rule")
    }
    if memory {
        sink.push_str(v.output.to_str())
    } else {
        flush(v)
    }
    v.status
}
