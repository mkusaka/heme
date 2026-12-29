use std.str
use syntax
use regex

fn cls(name: str, utf: bool) -> str {
    if !syntax.member(name, "alnum alpha blank cntrl digit graph lower print punct space upper xdigit") {
        return ""
    }
    if !utf {
        return "[:" + name + ":]"
    }
    if name == "alnum" {
        return "\\p{Alphabetic}\\p{Nd}"
    }
    if name == "alpha" {
        return "[\\p{Alphabetic}\\p{Nd}--0-9]"
    }
    if name == "blank" {
        return "\\x09 \\u{1680}\\u{2000}-\\u{200a}\\u{202f}\\u{205f}\\u{3000}"
    }
    if name == "cntrl" {
        return "\\x00-\\x1f\\x7f-\\u{9f}"
    }
    if name == "graph" {
        return "[\\p{Assigned}--\\x00-\\x20\\x7f-\\u{9f}\\u{1680}\\u{2000}-\\u{200a}\\u{2028}\\u{2029}\\u{202f}\\u{205f}\\u{3000}]"
    }
    if name == "lower" {
        return "\\p{Lowercase}"
    }
    if name == "upper" {
        return "\\p{Uppercase}"
    }
    if name == "print" {
        return "[\\p{Assigned}--\\x00-\\x1f\\x7f-\\u{9f}]"
    }
    if name == "punct" {
        return "\\p{P}\\p{S}"
    }
    if name == "space" {
        return "\\x09-\\x0d \\u{1680}\\u{2000}-\\u{200a}\\u{2028}\\u{2029}\\u{202f}\\u{205f}\\u{3000}"
    }
    "[:" + name + ":]"
}

fn hex(c: i64) -> str {
    let s = "0123456789abcdef"
    str.from_byte(str.byte_at(s, c / 16)) + str.from_byte(str.byte_at(s, c % 16))
}

// Return '=' and the translated pattern or '!' and a diagnostic.
fn redundant(s: str) -> bool {
    let n = str.len(s)
    if n < 2 || str.byte_at(s, 0) != 40 || str.byte_at(s, n - 1) != 41 {
        return false
    }
    var level = 0
    var esc = false
    for k in 0..n - 1 {
        let c = str.byte_at(s, k)
        if esc {
            esc = false
            continue
        }
        if c == 92 {
            esc = true
            continue
        }
        if c == 91 {
            return false
        }
        if c == 40 {
            level += 1
        }
        if c == 41 {
            level -= 1
        }
        if level == 0 {
            return false
        }
    }
    level == 1 && !esc
}

// Match raw bytes, but return offsets in the VM's NUL-safe representation.
// Only binary records need a map. Each entry denotes one raw byte boundary.
pub fn boundaries(s: str, t: Bytes) -> Vec[i64] {
    var offsets: Vec[i64] = Vec.new()
    if t.len() != str.len(s) {
        var pos = 0
        for i in 0..t.len() {
            offsets.push(pos)
            pos += 1
            if t[i] == 0 || t[i] == 192 { pos += 1 }
        }
        offsets.push(pos)
    }
    offsets
}

pub fn find_encoded(r: Vec[i64], t: Bytes, from: i64, offsets: Vec[i64]) -> Vec[i64] {
    if offsets.len() == 0 { return regex.find(r, t, from, t.len()) }
    var lo = 0
    var hi = offsets.len()
    while lo < hi {
        let mid = (lo + hi) / 2
        if offsets[mid] < from { lo = mid + 1 } else { hi = mid }
    }
    var hit = regex.find(r, t, lo, t.len())
    if hit.len() >= 2 {
        hit[0] = offsets[hit[0]]
        hit[1] = offsets[hit[1]]
    }
    hit
}

pub fn translate(raw: str, utf: bool) -> str {
    var s = raw
    while redundant(s) {
        s = str.slice(s, 1, str.len(s) - 1)
    }
    var out = Bytes.new()
    out.push(61)
    var depth = 0
    var i = 0
    let n = str.len(s)
    var atom = false
    var bracket = false
    var start = 0
    var dollar = false
    var prev = 0
    while i < n {
        let c = str.byte_at(s, i)
        let d = str.byte_at(s, i + 1)
        i += 1
        if c == 192 && (d == 1 || d == 2) {
            i += 1
            if d == 1 { out.push_str("\\x00") } else if utf { out.push_str("\\u{dcc0}") } else { out.push_str("\\xc0") }
            atom = true
            prev = 0
            dollar = false
            continue
        }
        if c == 92 {
            if i == n {
                return "!trailing backslash in regular expression"
            }
            i += 1
            if d == 117 {
                let first = i
                var cp = 0
                while i < n && i < first + 8 {
                    let v = str.find("0123456789abcdef", str.to_lower(str.from_byte(str.byte_at(s, i))))
                    if v < 0 {
                        break
                    }
                    cp = cp * 16 + v
                    i += 1
                }
                if i == first {
                    out.push(117)
                } else if utf {
                    out.push_str("\\u{" + str.slice(s, first, i) + "}")
                } else if cp < 256 {
                    out.push_str("\\x" + hex(cp))
                } else {
                    out.push_str("[^\\x00-\\xff]")
                }
            } else if d == 120 || (d >= 48 && d <= 55) {
                let begin = i - 2
                var k = 0
                while k < 2 && i < n {
                    let x = str.byte_at(s, i)
                    if d == 120 {
                        if !str.contains("0123456789abcdefABCDEF", str.from_byte(x)) {
                            break
                        }
                    } else if x < 48 || x > 55 {
                        break
                    }
                    i += 1
                    k += 1
                }
                let b = syntax.decode(syntax.unescape(str.slice(s, begin, i)))
                let x = b[0]
                if x >= 128 && utf {
                    out.push_str("\\u{dc" + hex(x) + "}")
                } else {
                    out.push_str("\\x" + hex(x))
                }
            } else if d == 98 {
                out.push_str("\\x08")
            } else if syntax.alpha(d) && !str.contains("anfrtv", str.from_byte(d)) {
                out.push(d)
            } else {
                out.push(92)
                out.push(d)
            }
            atom = true
            prev = 0
            dollar = false
            continue
        }
        if bracket {
            if c == 93 && i > start + 1 {
                bracket = false
                atom = true
                out.push(c)
                continue
            }
            if c == 91 && (d == 58 || d == 46 || d == 61) {
                let j = str.find_from(s, str.from_byte(d) + "]", i + 1)
                if j < 0 {
                    return "!unterminated bracket expression"
                }
                let name = str.slice(s, i + 1, j)
                if d == 58 {
                    let t = cls(name, utf)
                    if t == "" {
                        return "!unknown POSIX character class"
                    }
                    out.push_str(t)
                } else {
                    if name == "" {
                        return "!empty collating or equivalence element"
                    }
                    if str.len(name) > 1 {
                        return "!unsupported multi-character collating element"
                    }
                    if i > start + 2 && str.byte_at(s, i - 2) == 45 {
                        return "!invalid range endpoint in bracket expression"
                    }
                    out.push_str(name)
                }
                i = j + 2
                if d == 61 && str.byte_at(s, i) == 45 {
                    out.push_str("\\-")
                    i += 1
                }
                continue
            }
            if c == 45 && i > start + 1 && d != 93 && d != 91 && d != 92 && d > 0 && str.byte_at(s, i - 2) > d {
                return "!inverted range in bracket expression"
            }
            if c >= 128 && !utf {
                out.push_str("\\x" + hex(c))
                continue
            }
            if c == 93 || c == 91 {
                out.push(92)
            }
            out.push(c)
            continue
        }
        if c == 94 && dollar {
            return "!invalid anchor sequence '$^'"
        }
        if c != 41 {
            dollar = c == 36
        }
        if c == 91 {
            start = i
            if d == 94 {
                start += 1
            }
            bracket = true
            out.push(c)
            continue
        }
        if c == 40 {
            depth += 1
            atom = false
            out.push_str("(?:")
            continue
        }
        if c == 41 {
            if depth == 0 {
                out.push(92)
            } else {
                depth -= 1
            }
            atom = true
            out.push(c)
            continue
        }
        if c == 124 {
            atom = false
            out.push(c)
            continue
        }
        if c == 42 || c == 43 || c == 63 {
            if !atom {
                return "!quantifier without preceding atom"
            }
            if prev == 43 && c == 63 {
                let old = out.to_str()
                out = Bytes.from_str(str.slice(old, 0, str.len(old) - 1))
                out.push(42)
            } else {
                out.push(c)
            }
            prev = c
            continue
        }
        if c == 123 {
            var j = i
            while syntax.digit(str.byte_at(s, j)) {
                j += 1
            }
            var valid = j > i && atom
            let lo = str.parse_i64_or(str.slice(s, i, j), 256)
            var hi = lo
            if str.byte_at(s, j) == 44 {
                j += 1
                let a = j
                while syntax.digit(str.byte_at(s, j)) {
                    j += 1
                }
                if j > a {
                    hi = str.parse_i64_or(str.slice(s, a, j), 256)
                }
            }
            if valid && str.byte_at(s, j) == 125 {
                if hi > 255 || lo > 255 {
                    return "!repetition bound exceeds 255"
                }
                if hi < lo {
                    return "!repetition bound min exceeds max"
                }
                out.push_str(str.slice(s, i - 1, j + 1))
                i = j + 1
                continue
            }
            out.push(92)
        }
        if c == 125 {
            out.push(92)
        }
        prev = c
        atom = true
        out.push(c)
    }
    if bracket {
        return "!unterminated bracket expression"
    }
    if depth != 0 {
        return "!unmatched '(' in regular expression"
    }
    out.to_str()
}

pub fn compile(pat: str, utf: bool, para: bool) -> Vec[i64] {
    let t = translate(pat, utf)
    var s = str.slice(t, 1, str.len(t))
    if para {
        s = "\\n|" + s
    }
    var options = "ls"
    if !utf {
        options = "bls"
    }
    regex.compile(Bytes.from_str(s), options)
}

pub fn error(pat: str, utf: bool) -> str {
    let t = translate(pat, utf)
    if str.starts_with(t, "!") {
        return str.slice(t, 1, str.len(t))
    }
    if str.contains(pat, "(") {
        let r = compile(pat, utf, false)
        if r[3] == 5 {
            return "regular expression too deeply nested"
        }
    }
    ""
}
