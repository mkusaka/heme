use std.str
use types.{Cmd, Addr, Config, Pattern, at, bad, die, digit, has, append, find}
use bre

fn blank(c: i64) -> bool { c == 32 || c == 9 }

fn blanks(s: Bytes, mut i: i64) {
    while blank(at(s, i)) { i += 1 }
}

fn end(c: i64) -> bool { c < 0 || c == 10 || c == 59 || c == 125 || c == 35 }

// Sed saturates at UINT64_MAX before q/Q narrow to one byte. Counts
// beyond the signed range exceed every possible in-memory input length.
fn decimal(s: Bytes, mut i: i64, narrow: bool) -> i64 {
    var hi = 0
    var lo = 0
    while digit(at(s, i)) {
        let x = lo*10 + s[i] - 48
        i += 1
        lo = x & 4294967295
        hi = hi*10 + (x >> 32)
        if hi > 4294967295 { hi = 4294967295; lo = hi }
    }
    if narrow { return lo & 255 }
    if hi >= 2147483648 { return 9223372036854775807 }
    (hi << 32) + lo
}

fn number(s: Bytes, mut i: i64) -> i64 { decimal(s, mut i, false) }

fn unterminated(op: i64) {
    if op == 's' { bad("unterminated `s' command") }
    if op == 'y' { bad("unterminated `y' command") }
    bad("unterminated address regex")
}

// modes: pattern (0), replacement (1), transliteration (2)
fn scan(s: Bytes, mut i: i64, delim: i64, op: i64, mode: i64, cfg: Config, br: Bytes) -> Bytes {
    var d = Bytes.new()
    var inside = false
    var first = false
    while i < s.len() {
        let c = s[i]
        i += 1
        if c == 10 { break }
        if !inside {
            if c == delim { return d }
            if c == 92 {
                if i >= s.len() || (s[i] == 10 && at(br, i) > 0) { break }
                if s[i] != delim || (mode != 0 && delim == 38) { d.push(92) }
                d.push(s[i])
                i += 1
                continue
            }
            if c == 91 && mode == 0 {
                inside = true
                first = true
                d.push(91)
                if at(s, i) == 94 {
                    d.push(94)
                    i += 1
                }
                continue
            }
        } else {
            if c == 93 && !first { inside = false }
            first = false
            if c == 92 {
                if at(s, i) == 10 || i == s.len() { break }
                let a = i - 1
                if cfg.posix == 0 { bre.gnu_escape(s, mut i, false, true) }
                append(mut d, s, a, i)
                continue
            }
            if c == 91 && has(":.=", at(s, i)) {
                let a = i - 1
                let k = s[i]
                i += 1
                while i < s.len() && s[i] != 10 && !(s[i] == k && at(s, i + 1) == 93) { i += 1 }
                if i == s.len() || s[i] == 10 { break }
                i += 2
                append(mut d, s, a, i)
                continue
            }
        }
        d.push(c)
    }
    unterminated(op)
    d
}

fn address(s: Bytes, mut i: i64, cfg: Config, br: Bytes, mut table: Vec[Pattern], second: bool) -> Addr {
    let c = at(s, i)
    var a = Addr { kind: 0, n: 0, step: 0 }
    if digit(c) {
        a.kind = 1
        a.n = number(s, mut i)
        if at(s, i) == 126 {
            i += 1
            if !digit(at(s, i)) { bad("unexpected `,'") }
            if cfg.posix != 0 { bad("invalid usage of ~ in --posix mode") }
            a.step = number(s, mut i)
            if a.step > 0 { a.kind = 3 }
        }
    } else if c == 36 {
        i += 1
        a.kind = 2
    }
    else if c == 47 || c == 92 {
        i += 1
        var delim = 47
        if c == 92 {
            delim = at(s, i)
            i += 1
        }
        let raw = scan(s, mut i, delim, 0, 0, cfg, br)
        var ic = false
        var m = false
        while cfg.posix == 0 && has("IM", at(s, i)) {
            if s[i] == 73 { ic = true } else { m = true }
            i += 1
        }
        a.kind = 4
        a.n = bre.compile_sed_regex(raw, cfg, ic, m, mut table)
    } else if second {
        if c == 43 || c == 126 {
            if cfg.posix != 0 { bad("invalid usage of " + s.slice_str(i, 1) + "N in --posix mode") }
            i += 1
            if !digit(at(s, i)) { bad("unexpected `,'") }
            a.kind = if c == 43 { 5 } else { 6 }
            a.n = number(s, mut i)
        } else { bad("unexpected `,'") }
    }
    a
}

fn filename(s: Bytes, mut i: i64, mut files: StrVec) -> i64 {
    blanks(s, mut i)
    let a = i
    i = find(s, 10, i)
    if i == a { bad("missing filename in r/R/w/W commands") }
    let name = s.slice_str(a, i - a)
    for j in 0..files.len() {
        if str.eq(files.get(j), name) { return j }
    }
    files.push(name)
    files.len() - 1
}

fn replacement(raw: Bytes, cfg: Config, mut cmd: Cmd) {
    var i = 0
    while i < raw.len() {
        let b = raw[i]
        i += 1
        if b == 38 { cmd.parts.push(256) }
        else if b == 92 {
            if i == raw.len() { break }
            let e = raw[i]
            if digit(e) {
                cmd.parts.push(256 + e - 48)
                if e - 48 > cmd.group { cmd.group = e - 48 }
                i += 1
            }
            else if cfg.posix == 0 && has("ulULE", e) {
                cmd.parts.push(512 + e)
                i += 1
            }
            else {
                let v = bre.gnu_escape(raw, mut i, true, false)
                if v >= 0 { cmd.parts.push(v) } else {
                    cmd.parts.push(e)
                    i += 1
                }
            }
        } else { cmd.parts.push(b) }
    }
}

fn subst(s: Bytes, mut i: i64, cfg: Config, br: Bytes, mut table: Vec[Pattern], mut files: StrVec, mut cmd: Cmd) {
    let delim = at(s, i)
    i += 1
    if delim < 0 || delim == 10 { unterminated(cmd.op) }
    if cmd.op == 121 {
        let x = bre.decode(scan(s, mut i, delim, 121, 2, cfg, br), true)
        let y = bre.decode(scan(s, mut i, delim, 121, 2, cfg, br), true)
        if x.len() != y.len() { bad("strings for `y' command are different lengths") }
        for j in 0..256 { cmd.text.push(j) }
        for j in 0..x.len() { cmd.text[x[j]] = y[j] }
        return
    }
    let pat = scan(s, mut i, delim, 115, 0, cfg, br)
    let raw = scan(s, mut i, delim, 115, 1, cfg, br)
    replacement(raw, cfg, mut cmd)
    var ic = false
    var m = false
    while true {
        blanks(s, mut i)
        let f = at(s, i)
        if end(f) { break }
        i += 1
        if f == 'g' {
            if cmd.global != 0 { bad("multiple `g' options to `s' command") }
            cmd.global = 1
        }
        else if f == 'p' { cmd.print = 1 }
        else if cfg.posix == 0 && has("iI", f) { ic = true }
        else if cfg.posix == 0 && has("mM", f) { m = true }
        else if digit(f) {
            if cmd.nth > 0 { bad("multiple number options to `s' command") }
            i -= 1
            cmd.nth = number(s, mut i)
            if cmd.nth == 0 { bad("number option to `s' command may not be zero") }
        } else if f == 'w' {
            cmd.file = filename(s, mut i, mut files)
            break
        }
        else { bad("unknown option to `s'") }
    }
    cmd.re = bre.compile_sed_regex(pat, cfg, ic, m, mut table)
    if cmd.re >= 0 {
        let p: Pattern = table[cmd.re]
        if p.code[2] < cmd.group { bad("invalid reference on `s' command's RHS") }
    }
}

fn text(s: Bytes, mut i: i64, cfg: Config, br: Bytes, mut cmd: Cmd) {
    blanks(s, mut i)
    let c = at(s, i)
    if c < 0 || c == 10 || (c != 92 && cfg.posix != 0) { bad("expected \\ after `a', `c' or `i'") }
    var inline = false
    if c == 92 {
        i += 1
        if i == s.len() {
            cmd.target = -1
            return
        }
        if s[i] == 10 {
            if cfg.posix != 0 && at(br, i) == 1 { bad("incomplete command") }
            i += 1
        } else { inline = true }
    }
    var raw = Bytes.new()
    if inline && at(s, i) == 92 {
        raw.push(92)
        i += 1
    }
    while i < s.len() && s[i] != 10 {
        let b = s[i]
        i += 1
        if b == 92 {
            if i == s.len() {
                if cfg.posix != 0 { bad("incomplete command") }
                append(mut cmd.text, raw, 0, raw.len())
                return
            }
            if s[i] == 10 && at(br, i) == 1 {
                if cfg.posix != 0 { bad("incomplete command") }
            }
            else { raw.push(92) }
            if s[i] == 10 && at(br, i) == 2 {
                raw.push(10)
                break
            }
            raw.push(s[i])
            i += 1
        } else { raw.push(b) }
    }
    let d = bre.decode(raw, false)
    append(mut cmd.text, d, 0, d.len())
}

fn resolve(mut code: Vec[Cmd]) {
    var i = code.len()
    while i > 0 {
        i -= 1
        var cmd: Cmd = code[i]
        if !has("btT", cmd.op) { continue }
        cmd.target = code.len()
        if str.len(cmd.name) > 0 {
            var j = code.len()
            while j > 0 {
                j -= 1
                let lbl: Cmd = code[j]
                if lbl.op == 58 && str.eq(lbl.name, cmd.name) {
                    cmd.target = j
                    break
                }
            }
            if cmd.target == code.len() { die("can't find label for jump to `" + cmd.name + "'", 4) }
        }
        code[i] = cmd
    }
}

pub fn parse_program(s: Bytes, br: Bytes, mut cfg: Config, mut table: Vec[Pattern], mut files: StrVec, mut code: Vec[Cmd]) {
    var i = 0
    var stack: Vec[i64] = Vec.new()
    var depth = 0
    if at(s, 0) == 35 && at(s, 1) == 110 { cfg.quiet = 1 }
    while i < s.len() {
        if blank(s[i]) || s[i] == 59 || s[i] == 10 {
            i += 1
            continue
        }
        if s[i] == 35 {
            i = find(s, 10, i)
            continue
        }
        let a = address(s, mut i, cfg, br, mut table, false)
        blanks(s, mut i)
        var b = Addr { kind: 0, n: 0, step: 0 }
        if a.kind != 0 && at(s, i) == 44 {
            i += 1
            blanks(s, mut i)
            b = address(s, mut i, cfg, br, mut table, true)
            blanks(s, mut i)
        }
        if a.kind == 1 && a.n == 0 && (cfg.posix != 0 || b.kind != 4) { bad("invalid usage of line address 0") }
        var neg = 0
        if at(s, i) == 33 {
            neg = 1
            i += 1
            blanks(s, mut i)
            if at(s, i) == 33 { bad("multiple `!'s") }
        }
        if i == s.len() { bad("missing command") }
        let op = s[i]
        i += 1
        if op == 35 { bad("comments don't accept any addresses") }
        var parts: Vec[i64] = Vec.new()
        var cmd = Cmd { op: op, a: a, b: b, neg: neg, target: 0, re: -1, parts: parts, nth: 0, global: 0, print: 0, group: 0, text: Bytes.new(), file: -1, name: "" }
        if op == 123 {
            if depth == stack.len() { stack.push(code.len()) } else { stack[depth] = code.len() }
            depth += 1
            code.push(cmd)
            continue
        } else if op == 125 {
            if depth == 0 || a.kind != 0 || neg != 0 { bad("unexpected `}'") }
            depth -= 1
            let j = stack[depth]
            var start: Cmd = code[j]
            start.target = code.len()
            code[j] = start
        } else if !has("syaicrRwWbtT:lqQdDpPnNhHgGx=Fz", op) || (cfg.posix != 0 && has("QTRWFz", op)) {
            let shown = if op >= 128 { "�" } else { s.slice_str(i - 1, 1) }
            bad("unknown command: `" + shown + "'")
        } else if has("sy", op) { subst(s, mut i, cfg, br, mut table, mut files, mut cmd) }
        else if has("aic", op) { text(s, mut i, cfg, br, mut cmd) }
        else if has("rRwW", op) { cmd.file = filename(s, mut i, mut files) }
        else if has(":btT", op) {
            if op == 58 && (a.kind != 0 || neg != 0) { bad(": doesn't want any addresses") }
            blanks(s, mut i)
            let start = i
            while i < s.len() && !blank(s[i]) && !end(s[i]) { i += 1 }
            if op == 58 && start == i { bad("\":\" lacks a label") }
            cmd.name = s.slice_str(start, i - start)
            code.push(cmd)
            continue
        } else if has("lqQ", op) {
            if op != 108 && b.kind != 0 { bad("command only uses one address") }
            if op == 108 { cmd.target = cfg.width }
            blanks(s, mut i)
            if cfg.posix == 0 && digit(at(s, i)) { cmd.target = decimal(s, mut i, op != 108) }
        }
        if op != 125 { code.push(cmd) }
        blanks(s, mut i)
        if !end(at(s, i)) { bad("extra characters after command") }
    }
    if depth != 0 { bad("unmatched `{'") }
    resolve(mut code)
}
