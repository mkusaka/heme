use std.str
use types.{Config, Pattern, bad, at, digit, upper, has, append}
use regex

// i points just after the backslash. Leave unrecognized escapes untouched.
pub fn gnu_escape(s: Bytes, mut i: i64, lf: bool, scan: bool) -> i64 {
    let c = at(s, i)
    let v = match c { 97 => 7, 102 => 12, 110 => 10, 114 => 13, 116 => 9, 118 => 11, 92 => 92, _ => -1 }
    if v >= 0 {
        i += 1
        return v
    }
    if c == 'c' && i + 1 < s.len() {
        let a = s[i + 1]
        if a != 92 {
            i += 2
            return upper(a) ^ 64
        }
        if i + 2 >= s.len() { return -1 }
        let b = s[i + 2]
        if b != 92 && !(lf && b == 10) {
            if scan {
                i += 2
                return 0
            }
            bad("recursive escaping after \\c not allowed")
        }
        i += 3
        return b ^ 64
    }
    let base = match c { 120 => 16, 111 => 8, 100 => 10, _ => 0 }
    if base == 0 { return -1 }
    var x = 0
    var j = i + 1
    while j < s.len() && j <= i + 3 && (base != 16 || j <= i + 2) {
        let b = s[j]
        var n = b - 48
        if !digit(b) {
            n = (b | 32) - 87
            if n < 10 { break }
        }
        if n >= base { break }
        x = x*base + n
        j += 1
    }
    if j == i + 1 { return -1 }
    i = j
    x & 255
}

pub fn decode(s: Bytes, lf: bool) -> Bytes {
    var d = Bytes.new()
    var i = 0
    while i < s.len() {
        if s[i] == 92 {
            i += 1
            if i == s.len() { break }
            let v = gnu_escape(s, mut i, lf, false)
            if v >= 0 {
                d.push(v)
                continue
            }
        }
        d.push(s[i])
        i += 1
    }
    d
}

fn literal(mut d: Bytes, c: i64) {
    if c >= 32 && c < 127 && !has(".()[]{}^$*+?|\\-&~", c) {
        d.push(c)
        return
    }
    d.push_str("\\x")
    d.push(str.byte_at("0123456789abcdef", c/16))
    d.push(str.byte_at("0123456789abcdef", c%16))
}

fn atom(s: Bytes, mut i: i64, posix: bool, mut d: Bytes) -> i64 {
    let c = at(s, i)
    i += 1
    if c == '[' && has(":.=", at(s, i)) {
        let k = s[i]
        i += 1
        let a = i
        while i < s.len() && !(s[i] == k && at(s, i + 1) == ']') { i += 1 }
        if k == ':' {
            append(mut d, s, a - 2, i + 2)
            i += 2
            return -1
        }
        if i != a + 1 { bad("Invalid collation character") }
        i += 2
        return s[a]
    }
    if c == 92 && !posix {
        let v = gnu_escape(s, mut i, false, false)
        if v >= 0 { return v }
    }
    c
}

fn bracket(s: Bytes, mut i: i64, posix: bool, m: bool, mut d: Bytes) {
    d.push(91)
    if at(s, i) == 94 {
        d.push(94)
        i += 1
        if m { d.push_str("\\n") }
    }
    var first = true
    while i < s.len() {
        if !first && s[i] == 93 {
            i += 1
            d.push(93)
            return
        }
        first = false
        let lo = atom(s, mut i, posix, mut d)
        if lo >= 0 { literal(mut d, lo) }
        if at(s, i) == 45 && at(s, i + 1) != 93 {
            i += 1
            let hi = atom(s, mut i, posix, mut d)
            if lo < 0 || hi < lo { bad("Invalid range end") }
            d.push(45)
            literal(mut d, hi)
        }
    }
    bad("Unmatched [, [^, [:, [., or [=")
}

fn interval(s: Bytes, mut i: i64, bre: bool, mut d: Bytes) {
    let a = i
    var lo = 0
    var hi = 0
    while digit(at(s, i)) {
        if lo < 100000000 { lo = lo*10 + s[i] - 48 }
        i += 1
    }
    let comma = at(s, i) == 44
    if comma { i += 1 }
    let b = i
    while digit(at(s, i)) {
        if hi < 100000000 { hi = hi*10 + s[i] - 48 }
        i += 1
    }
    let end = i
    if bre {
        if at(s, i) != 92 { bad("Unmatched \\{") }
        i += 1
    }
    if at(s, i) != 125 { bad("Unmatched \\{") }
    i += 1
    if a == end || (end > b && hi < lo) { bad("Invalid content of \\{\\}") }
    d.push(123)
    if s[a] == 44 { d.push(48) }
    append(mut d, s, a, end)
    d.push(125)
}

fn wrap_tail(mut d: Bytes, start: i64) {
    let n = d.len()
    d.push_str("   ")
    var j = n
    while j > start {
        j -= 1
        d[j + 3] = d[j]
    }
    d[start] = 40
    d[start + 1] = 63
    d[start + 2] = 58
    d.push(41)
}

pub fn translate_sed_regex(s: Bytes, cfg: Config, m: bool) -> Bytes {
    var d = Bytes.new()
    var i = 0
    var groups = 0
    var stack: Vec[i64] = Vec.new()
    var depth = 0
    var branch = true
    var anchor = false
    var quant = false
    var start = 0
    let bre = cfg.ere == 0
    while i < s.len() {
        let esc = s[i] == 92
        if esc { i += 1 }
        let c = at(s, i)
        i += 1
        if c < 0 { bad("Trailing backslash") }
        let op = esc == bre && (!bre || cfg.posix == 0 || !has("|+?", c))
        if op && c == 40 {
            groups += 1
            if stack.len() == depth { stack.push(d.len()) } else { stack[depth] = d.len() }
            depth += 1
            d.push(c)
            branch = true
            anchor = false
            quant = false
            continue
        }
        if op && c == 124 {
            d.push(c)
            branch = true
            anchor = false
            quant = false
            continue
        }
        if !esc && c == 94 && (!bre || branch) {
            d.push(c)
            branch = false
            anchor = true
            quant = false
            continue
        }
        let leading = branch || anchor
        if (op && c == 123) || ((op && (c == 43 || c == 63) || (!esc && c == 42)) && !(bre && leading)) {
            if leading || (bre && quant && (c == 42 || c == 123)) { bad("Invalid preceding regular expression") }
            if quant { wrap_tail(mut d, start) }
            if c == 123 { interval(s, mut i, bre, mut d) } else { d.push(c) }
            quant = true
            continue
        }
        start = d.len()
        branch = false
        anchor = false
        quant = false
        if op && c == 41 {
            if depth == 0 { bad("Unmatched ) or \\)") }
            depth -= 1
            start = stack[depth]
            d.push(c)
        } else if esc {
            if c >= 49 && c <= 57 {
                if groups < c - 48 { bad("Invalid back reference") }
                d.push(92)
                d.push(c)
            } else if has("wWsSbB<>", c) {
                d.push(92)
                d.push(c)
            }
            else if c == 96 { d.push_str("\\A") } else if c == 39 { d.push_str("\\z") }
            else {
                i -= 1
                let v = gnu_escape(s, mut i, true, false)
                if v < 0 {
                    i += 1
                    literal(mut d, c)
                } else { literal(mut d, v) }
            }
        } else if c == 91 { bracket(s, mut i, cfg.posix != 0, m, mut d) }
        else if c == 46 || (c == 36 && (!bre || i == s.len() || (at(s, i) == 92 && has(")|", at(s, i + 1))))) { d.push(c) }
        else { literal(mut d, c) }
    }
    if depth != 0 { bad("Unmatched ( or \\(") }
    d
}

pub fn compile_sed_regex(s: Bytes, cfg: Config, ic: bool, m: bool, mut table: Vec[Pattern]) -> i64 {
    if s.len() == 0 {
        if ic || m { bad("cannot specify modifiers on empty regexp") }
        return -1
    }
    let p = translate_sed_regex(s, cfg, m)
    var opts = "bls"
    if m { opts = "blm" }
    if ic { opts = opts + "i" }
    var r = regex.compile(p, opts)
    if m && cfg.sep == 0 {
        r[10] = 2
        r[13] = 0
    }
    if r[3] == 13 { bad("Invalid character class name") }
    if r[3] != 0 { bad("Invalid regular expression") }
    var cache: Vec[i64] = Vec.new()
    var cap: Vec[i64] = Vec.new()
    var marks: Vec[i64] = Vec.new()
    var queue: Vec[i64] = Vec.new()
    var next: Vec[i64] = Vec.new()
    table.push(Pattern { code: r, cache: cache, cap: cap, marks: marks, queue: queue, next: next })
    table.len() - 1
}
