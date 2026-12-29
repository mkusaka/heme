use std.str
use std.sys
use std.fs
use syntax
use value
use num
use record

fn fail(msg: str, buf: Bytes) with fs.Write {
    if buf.len() > 0 {
        fs.write_bytes("/dev/stdout", syntax.decode(buf.to_str()))
    }
    eprintln("hawk: " + msg)
    sys.exit(2)
}

fn argval(v: StrVec, i: i64, buf: Bytes) -> str with fs.Write {
    if i >= v.len() {
        fail("not enough arguments to satisfy format string", buf)
    }
    v.get(i)
}

fn digits(n: i64, base: i64) -> str {
    if base == 10 && n >= 0 {
        return str.from_i64(n)
    }
    var x = n
    var s = ""
    while true {
        var r = x % base
        if x < 0 {
            let h = (x >> 1) & 9223372036854775807
            r = ((h % base) * 2 + (x & 1)) % base
            x = h / (base / 2)
        } else {
            x = x / base
        }
        s = str.slice("0123456789abcdef", r, r + 1) + s
        if x == 0 {
            break
        }
    }
    s
}

pub fn format(v: StrVec, conv: str, utf: bool, buf: Bytes) -> str with fs.Write {
    let s = value.text(argval(v, 0, buf), conv)
    let n = str.len(s)
    var i = 0
    var j = 1
    var out = Bytes.new()
    while i < n {
        let ch = str.byte_at(s, i)
        i += 1
        if ch != 37 {
            out.push(ch)
            continue
        }
        if str.byte_at(s, i) == 37 {
            out.push(37)
            i += 1
            continue
        }
        let start = i
        while i < n && str.contains("-+ #0'", str.from_byte(str.byte_at(s, i))) {
            i += 1
        }
        let flags = str.slice(s, start, i)
        var left = str.contains(flags, "-")
        let alt = str.contains(flags, "#")
        var w = 0
        var p = 0 - 1
        for k in 0..2 {
            if k == 1 {
                if str.byte_at(s, i) != 46 {
                    break
                }
                i += 1
            }
            var a = 0
            var neg = false
            if k == 1 && str.byte_at(s, i) == 45 {
                i += 1
                neg = true
            }
            if str.byte_at(s, i) == 42 {
                i += 1
                a = value.intv(argval(v, j, buf))
                j += 1
            } else {
                while syntax.digit(str.byte_at(s, i)) {
                    a = a * 10 + str.byte_at(s, i) - 48
                    i += 1
                    if a > 1000000 {
                        break
                    }
                }
            }
            if a > 1000000 || a < (0 - 1000000) {
                fail("printf width or precision exceeds 1000000", buf)
            }
            if k == 0 {
                w = a
                if w < 0 {
                    left = true
                    w = 0 - w
                }
            } else if !neg {
                p = a
            }
        }
        if i < n && str.contains("hljztL", str.from_byte(str.byte_at(s, i))) {
            let mod = str.byte_at(s, i)
            i += 1
            if (mod == 104 || mod == 108) && mod == str.byte_at(s, i) {
                i += 1
            }
        }
        let m = str.from_byte(str.byte_at(s, i))
        i += 1
        if m == "%" {
            out.push(37)
            continue
        }
        if m == "$" {
            fail("'$' not permitted in awk formats", buf)
        }
        if m == "" || !str.contains("diouxXfFeEgGaAsc", m) {
            fail("weird printf conversion", buf)
        }
        let a = argval(v, j, buf)
        j += 1
        var body = ""
        var prefix = ""
        var zero = str.contains(flags, "0") && !left
        if m == "s" || m == "c" {
            zero = false
            body = value.text(a, conv)
            if m == "c" {
                if value.numeric(a) || body == "" {
                    var b = Bytes.new()
                    let cv = num.wrap(value.num(a), false)
                    if utf {
                        syntax.codepoint(mut b, cv)
                    } else {
                        syntax.put(mut b, cv & 255)
                    }
                    body = b.to_str()
                } else {
                    body = record.substr(body, 1, 1, utf)
                }
            } else if p >= 0 {
                body = record.substr(body, 1, p, utf)
            }
        } else {
            let f = value.num(a)
            if str.contains("diouxX", m) {
                let signed = m == "d" || m == "i"
                var x = num.wrap(f, !signed)
                var base = 10
                if m == "o" {
                    base = 8
                }
                if m == "x" || m == "X" {
                    base = 16
                }
                if signed && f < 0.0 && num.finite(f) && x != 0 {
                    prefix = "-"
                    if x != (1 << 63) {
                        x = 0 - x
                    }
                }
                body = digits(x, base)
                if signed && num.finite(f) && (f >= 9223372036854775808.0 || f < (0.0 - 9223372036854775808.0)) {
                    body = str.strip_prefix(num.real(f, "f", 0, false), "-")
                }
                if m == "X" {
                    body = str.to_upper(body)
                }
                if p >= 0 {
                    zero = false
                    if p == 0 && x == 0 {
                        body = ""
                    }
                    body = str.pad_left(body, p, "0")
                }
                if alt && base == 8 && !str.starts_with(body, "0") {
                    prefix = "0"
                }
                if alt && base == 16 && x != 0 {
                    prefix = "0" + m
                }
            } else {
                body = num.real(f, m, p, alt)
                if str.starts_with(body, "-") {
                    prefix = "-"
                    body = value.raw(body)
                }
                if !num.finite(f) {
                    zero = false
                }
            }
            if prefix == "" && !str.contains("ouxX", m) {
                if str.contains(flags, "+") {
                    prefix = "+"
                } else if str.contains(flags, " ") {
                    prefix = " "
                }
            }
            if zero && (m == "a" || m == "A") && num.finite(f) {
                prefix = prefix + str.slice(body, 0, 2)
                body = str.slice(body, 2, str.len(body))
            }
        }
        let pad = w - record.length(body, utf) - str.len(prefix)
        var spaces = ""
        if pad > 0 {
            spaces = str.repeat(" ", pad)
        }
        if !left && !zero {
            out.push_str(spaces)
        }
        out.push_str(prefix)
        if zero && pad > 0 {
            out.push_str(str.repeat("0", pad))
        }
        out.push_str(body)
        if left {
            out.push_str(spaces)
        }
    }
    out.to_str()
}
