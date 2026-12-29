use std.str
use std.fs
use std.io
use types.{Cmd, Pattern, Config, append, assign, stdin, die, bad, has, find}
use addr
use subst
use fast
use std.sys

struct Reader { data: Bytes, pos: i64, file: i64, end: i64, status: i64, streaming: i64 }

struct Sink { data: Bytes, pending: i64 }

fn flush_due(cfg: Config, mut out: Sink) with fs.Write {
    if cfg.edit == 0 && cfg.unbuf != 0 && out.data.len() > 0 {
        if !fs.write_bytes("/dev/stdout", out.data) { die("write error", 4) }
        out.data.set_len(0)
    }
}

fn more(mut r: Reader, files: StrVec, cfg: Config) -> bool with fs.Read {
    while r.pos >= r.data.len() {
        if r.streaming != 0 {
            r.data.set_len(0)
            r.pos = 0
            while !sys.stdin_eof() {
                let b = sys.read_stdin_bytes(1)
                if sys.stdin_eof() { break }
                let c = str.byte_at(b, 0)
                r.data.push(c)
                if c == cfg.sep { break }
            }
            if r.data.len() > 0 { return true }
            r.streaming = 0
        }
        if r.file + 1 >= r.end { return false }
        r.file += 1
        let name = files.get(r.file)
        if str.eq(name, "-") && cfg.unbuf != 0 {
            r.streaming = 1
            continue
        }
        if str.eq(name, "-") {
            let data = stdin()
            assign(mut r.data, data, 0, data.len())
            r.pos = 0
            continue
        }
        if cfg.edit != 0 && (fs.is_dir(name) || str.ends_with(name, "/")) { die("couldn't edit " + name + ": cannot edit a directory", 4) }
        if !fs.exists(name) || fs.is_dir(name) {
            var msg = "No such file or directory"
            if fs.is_dir(name) { msg = "Is a directory" }
            if cfg.edit != 0 { msg = "cannot stat input file" }
            io.eprintln("hsed: can't read " + name + ": " + msg)
            r.status = 2
            continue
        }
        if files.len() == 1 {
            r.data = fs.read_bytes(name)
            if r.data.len() == fs.file_size(name) { r.pos = 0; continue }
            io.eprintln("hsed: can't read " + name + ": Permission denied")
            r.status = 2
            r.pos = r.data.len()
            return false
        }
        let data = fs.read_bytes(name)
        if data.len() != fs.file_size(name) {
            io.eprintln("hsed: can't read " + name + ": Permission denied")
            r.status = 2
            continue
        }
        assign(mut r.data, data, 0, data.len())
        r.pos = 0
    }
    true
}

fn record(mut r: Reader, mut ps: Bytes, sep: i64) -> bool {
    let e = find(r.data, sep, r.pos)
    append(mut ps, r.data, r.pos, e)
    r.pos = e + 1
    e < r.data.len()
}

fn pending(mut out: Sink, sep: i64) {
    if out.pending != 0 {
        out.data.push(sep)
        out.pending = 0
    }
}

fn emit(mut out: Sink, ps: Bytes, term: bool, sep: i64, first: bool) {
    pending(mut out, sep)
    var end = ps.len()
    if first { end = find(ps, sep, 0) }
    append(mut out.data, ps, 0, end)
    if term || end < ps.len() { out.data.push(sep) } else { out.pending = 1 }
}

fn list(ps: Bytes, width: i64, sep: i64, mut out: Sink) {
    pending(mut out, sep)
    var col = 0
    for i in 0..ps.len() {
        let c = ps[i]
        let esc = match c { 7 => 97, 8 => 98, 9 => 116, 10 => 110, 11 => 118, 12 => 102, 13 => 114, 92 => 92, _ => 0 }
        let n = if esc != 0 { 2 } else if c < 32 || c > 126 { 4 } else { 1 }
        if width > 0 && col + n >= width {
            out.data.push(92)
            out.data.push(sep)
            col = 0
        }
        col += n
        if n == 1 { out.data.push(c) } else {
            out.data.push(92)
            if n == 2 { out.data.push(esc) } else {
                out.data.push(48 + c/64)
                out.data.push(48 + c/8%8)
                out.data.push(48 + c%8)
            }
        }
    }
    out.data.push(36)
    out.data.push(sep)
}

fn flush(mut out: Sink, mut queue: Bytes, sep: i64, mut queued: bool) {
    if queued || queue.len() > 0 {
        pending(mut out, sep)
        append(mut out.data, queue, 0, queue.len())
        queue.set_len(0)
        queued = false
    }
}

fn readfile(cmd: Cmd, names: StrVec, mut pos: Vec[i64], mut queue: Bytes, sep: i64) with fs.Read {
    let j = cmd.file
    let name = names.get(j)
    if !fs.is_file(name) { return }
    let data = fs.read_bytes(name)
    if cmd.op == 114 {
        append(mut queue, data, 0, data.len())
        return
    }
    if pos[j] >= data.len() { return }
    let e = find(data, sep, pos[j])
    append(mut queue, data, pos[j], e)
    if e < data.len() { queue.push(sep) }
    pos[j] = e + 1
}

fn writefile(cmd: Cmd, names: StrVec, ps: Bytes, term: bool, cfg: Config, mut out: Sink, mut writes: Vec[Sink]) {
    let j = cmd.file
    let name = names.get(j)
    if cfg.edit == 0 && str.eq(name, "/dev/stdout") {
        emit(mut out, ps, term, cfg.sep, cmd.op == 87)
        return
    }
    var dest: Sink = writes[j]
    emit(mut dest, ps, term, cfg.sep, cmd.op == 87)
    writes[j] = dest
}

fn execute(cfg: Config, code: Vec[Cmd], table: Vec[Pattern], names: StrVec, files: StrVec, mut r: Reader, mut out: Sink, mut writes: Vec[Sink], mut last: i64, mut ready: Vec[i64]) -> i64 with fs.Read + fs.Write {
    var ps = Bytes.new()
    var hs = Bytes.new()
    var scratch = Bytes.new()
    var queue = Bytes.new()
    var ht = true
    var line = 0
    let sep = cfg.sep
    var ranges: Vec[i64] = Vec.zeroed(code.len()*2)
    var pos: Vec[i64] = Vec.zeroed(names.len())
    var edges: Vec[i64] = Vec.zeroed(1024)
    let gate = fast.gate(code,table,cfg)
    while more(mut r, files, cfg) {
        if gate >= 0 {
            last = gate
            r.pos = fast.candidate(table,gate,r.data,sep,r.pos)
            if r.pos == r.data.len() { continue }
        }
        var cur = r.file
        line += 1
        ps.set_len(0)
        var term = record(mut r, mut ps, sep)
        var pc = 0
        var changed = false
        var auto = cfg.quiet == 0
        var quit = -1
        var queued = false
        while pc < code.len() {
            if cfg.unbuf != 0 { flush_due(cfg, mut out) }
            let cmd: Cmd = code[pc]
            let op = cmd.op
            var eof = false
            if cmd.a.kind == 2 || cmd.b.kind == 2 { eof = !more(mut r, files, cfg) }
            let mk = addr.matches(mut edges, cmd, line, eof, ps, table, mut last, mut ranges, pc)
            pc += 1
            if mk == 0 {
                if op == 123 { pc = cmd.target }
                continue
            }
            if op == 's' {
                let id = addr.resolve(cmd.re, mut last)
                var re: Pattern = table[id]
                if ready[id] == 0 && cfg.posix == 0 && re.code[2] < cmd.group { bad("invalid reference on `s' command's RHS") }
                ready[id] = 1
                if subst.apply(cmd,mut re,mut ps,mut scratch) {
                    changed = true
                    if cmd.print != 0 { emit(mut out, ps, term, sep, false) }
                    if cmd.file >= 0 { writefile(cmd, names, ps, term, cfg, mut out, mut writes) }
                }
            } else if op == 'y' {
                for k in 0..ps.len() { ps[k] = cmd.text[ps[k]] }
            }
            else if op == 'd' {
                auto = false
                break
            }
            else if op == 'D' {
                let k = find(ps, sep, 0)
                if k == ps.len() {
                    auto = false
                    break
                }
                assign(mut scratch, ps, k + 1, ps.len())
                assign(mut ps, scratch, 0, scratch.len())
                pc = 0
            } else if op == 'p' || op == 'P' { emit(mut out, ps, term, sep, op == 80) }
            else if op == 'n' || op == 'N' {
                if op == 110 && auto { emit(mut out, ps, term, sep, false) }
                if !more(mut r, files, cfg) {
                    if op == 110 || cfg.posix != 0 { auto = false }
                    break
                }
                flush(mut out, mut queue, sep, mut queued)
                if op == 110 { ps.set_len(0) } else { ps.push(sep) }
                cur = r.file
                line += 1
                term = record(mut r, mut ps, sep)
                changed = false
            } else if op == 'h' || op == 'H' {
                if op == 104 { hs.set_len(0) } else { hs.push(sep) }
                append(mut hs, ps, 0, ps.len())
                ht = term
            } else if op == 'g' || op == 'G' {
                if op == 103 { ps.set_len(0) } else { ps.push(sep) }
                append(mut ps, hs, 0, hs.len())
                term = ht
            } else if op == 'x' {
                assign(mut scratch, ps, 0, ps.len())
                assign(mut ps, hs, 0, hs.len())
                assign(mut hs, scratch, 0, scratch.len())
                let t = term
                term = ht
                ht = t
            } else if op == '=' || op == 'F' {
                pending(mut out, sep)
                if op == 61 { out.data.push_str(str.from_i64(line)) } else { out.data.push_str(files.get(cur)) }
                out.data.push(sep)
            } else if op == 'l' { list(ps, cmd.target, sep, mut out) }
            else if op == 'a' {
                if cmd.target >= 0 {
                    append(mut queue, cmd.text, 0, cmd.text.len())
                    queue.push(10)
                }
            }
            else if op == 'i' || op == 'c' {
                if cmd.target >= 0 && (op == 105 || mk == 2) { emit(mut out, cmd.text, true, sep, false) }
                if op == 99 {
                    auto = false
                    break
                }
            } else if op == 'Q' { return cmd.target & 255 }
            else if op == 'q' {
                quit = cmd.target & 255
                break
            }
            else if op == 'r' || op == 'R' {
                if op == 114 { queued = true }
                readfile(cmd, names, mut pos, mut queue, sep)
            }
            else if op == 'w' || op == 'W' { writefile(cmd, names, ps, term, cfg, mut out, mut writes) }
            else if op == 'b' { pc = cmd.target }
            else if op == 't' || op == 'T' {
                if changed == (op == 116) { pc = cmd.target }
                changed = false
            }
            else if op == 'z' { ps.set_len(0) }
        }
        if auto { emit(mut out, ps, term, sep, false) }
        if quit >= 0 { pending(mut out, sep) }
        flush(mut out, mut queue, sep, mut queued)
        if quit >= 0 { return quit }
        if cfg.unbuf != 0 { flush_due(cfg, mut out) }
    }
    -1
}

// Memory-backed driver for the same cycle interpreter as the file driver.
pub fn run_vm_bytes(cfg: Config, code: Vec[Cmd], table: Vec[Pattern], input: Bytes, mut output: Bytes) -> i64 with fs.Read + fs.Write {
    var ready: Vec[i64] = Vec.zeroed(table.len())
    for i in 0..code.len() {
        let c: Cmd = code[i]
        if c.re >= 0 { ready[c.re] = 1 }
    }
    var r = Reader { data: input, pos: 0, file: 0, end: 1, status: 0, streaming: 0 }
    var out = Sink { data: Bytes.new(), pending: 0 }
    var files = StrVec.new()
    files.push("-")
    var names = StrVec.new()
    var writes: Vec[Sink] = Vec.new()
    var last = -1
    let q = execute(cfg, code, table, names, files, mut r, mut out, mut writes, mut last, mut ready)
    append(mut output, out.data, 0, out.data.len())
    if q < 0 { 0 } else { q }
}

// Keep the existing inode and mode. Like tool-toml, recheck the bytes
// before publication. This is not atomic against concurrent writers.
fn commit(name: str, suffix: str, orig: Bytes, data: Bytes) with fs.Read + fs.Write {
    let now = fs.read_bytes(name)
    if now.len() != orig.len() || !now.slice_eq(0, orig.len(), orig, 0) { die("cannot edit changed input file", 4) }
    if str.len(suffix) > 0 {
        let backup = if str.contains(suffix, "*") { str.replace_all(suffix, "*", name) } else { name + suffix }
        if !str.eq(backup, name) {
            if !fs.write_bytes(backup, orig) { die("cannot rename file", 4) }
            let saved = fs.read_bytes(backup)
            if saved.len() != orig.len() || !saved.slice_eq(0, orig.len(), orig, 0) { die("cannot write backup", 4) }
        }
    }
    if data.len() == orig.len() && data.slice_eq(0, data.len(), orig, 0) { return }
    if !fs.write_bytes(name, data) { die("cannot write file", 4) }
}

pub fn run(cfg: Config, code: Vec[Cmd], table: Vec[Pattern], names: StrVec, files: StrVec) -> i64 with fs.Read + fs.Write {
    var writes: Vec[Sink] = Vec.new()
    var enabled: Vec[i64] = Vec.zeroed(names.len())
    var ready: Vec[i64] = Vec.zeroed(table.len())
    for j in 0..code.len() {
        let cmd: Cmd = code[j]
        if cmd.file >= 0 && has("wWs", cmd.op) { enabled[cmd.file] = 1 }
        if cmd.re >= 0 { ready[cmd.re] = 1 }
    }
    for j in 0..names.len() {
        writes.push(Sink { data: Bytes.new(), pending: 0 } )
        let name = names.get(j)
        if enabled[j] != 0 && !str.eq(name, "/dev/stdout") && !str.eq(name, "/dev/stderr") {
            if fs.is_dir(name) { die("couldn't open file " + name + ": Is a directory", 4) }
            if !fs.write_text(name, "") { die("couldn't open file " + name + ": No such file or directory", 4) }
        }
    }
    var out = Sink { data: Bytes.with_capacity(4096), pending: 0 }
    var last = -1
    var status = 0
    var i = 0
    while i < files.len() {
        let stop = if cfg.separate != 0 { i + 1 } else { files.len() }
        var r = Reader { data: Bytes.new(), pos: 0, file: i - 1, end: stop, status: 0, streaming: 0 }
        var q = -1
        if files.len() == 1 && cfg.unbuf == 0 && more(mut r, files, cfg) && fast.run_fast_plan(code, table, r.data, cfg, mut out.data) {
            r.pos = r.data.len()
        } else {
            q = execute(cfg, code, table, names, files, mut r, mut out, mut writes, mut last, mut ready)
        }
        if cfg.edit != 0 {
            if r.status == 0 { commit(files.get(i), cfg.suffix, r.data, out.data) }
            out.data.set_len(0)
            out.pending = 0
        }
        if status == 0 { status = r.status }
        if q >= 0 {
            if q != 0 && (cfg.edit == 0 || status == 0) { status = q }
            break
        }
        i = stop
    }
    if out.data.len() > 0 && !fs.write_bytes("/dev/stdout", out.data) { die("write error", 4) }
    for j in 0..names.len() {
        let sink: Sink = writes[j]
        if sink.data.len() > 0 && !fs.write_bytes(names.get(j), sink.data) { die("write error", 4) }
    }
    status
}
