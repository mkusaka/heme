use std.str
use syntax
use num
use builtins

// Empty = uninitialized, n = numeric, s = pure string, d = numeric input string.
pub fn raw(v: str) -> str {
    str.slice(v, 1, str.len(v))
}

pub fn integer(x: i64) -> str {
    "n" + str.from_i64(x)
}

pub fn boolean(x: bool) -> str {
    if x {
        "n1"
    } else {
        "n0"
    }
}

pub fn number(x: f64) -> str {
    "n" + num.repr(x)
}

fn endnum(s: str) -> i64 {
    var i = 0
    if str.byte_at(s, 0) == 45 || str.byte_at(s, 0) == 43 {
        i += 1
    }
    if i == 1 && str.len(s) == 4 && (str.byte_at(s, 1) == 105 || str.byte_at(s, 1) == 110 || str.byte_at(s, 1) == 73 || str.byte_at(s, 1) == 78) {
        let t = str.to_lower(str.slice(s, 1, 4))
        if t == "inf" || t == "nan" {
            return 4
        }
    }
    if !syntax.digit(str.byte_at(s, i)) && !(str.byte_at(s, i) == 46 && syntax.digit(str.byte_at(s, i + 1))) {
        return 0
    }
    syntax.number_end(s, i)
}

pub fn input(s: str) -> str {
    let t = str.trim(s)
    if t != "" && endnum(t) == str.len(t) {
        return "d" + s
    }
    "s" + s
}

pub fn num(v: str) -> f64 {
    if v == "" {
        return 0.0
    }
    let s = str.trim(raw(v))
    if str.byte_at(v, 0) == 110 {
        return str.parse_f64_or(s, 0.0)
    }
    str.parse_f64_or(str.slice(s, 0, endnum(s)), 0.0)
}

pub fn intv(v: str) -> i64 {
    num.trunc(num(v))
}

pub fn truth(v: str) -> bool {
    if str.byte_at(v, 0) == 115 {
        return str.len(v) > 1
    }
    !(num(v) == 0.0)
}

pub fn numeric(v: str) -> bool {
    str.byte_at(v, 0) != 115
}

pub fn real(x: f64, mode: str, prec: i64, alt: bool) -> str {
    num.real(x, mode, prec, alt)
}

fn custom(x: f64, fmt: str) -> str {
    var i = 0
    let n = str.len(fmt)
    var out = Bytes.new()
    var used = false
    while i < n {
        if str.byte_at(fmt, i) != 37 || i + 1 == n {
            out.push(str.byte_at(fmt, i))
            i += 1
            continue
        }
        i += 1
        if str.byte_at(fmt, i) == 37 {
            out.push(37)
            i += 1
            continue
        }
        if used {
            break
        }
        used = true
        let a = i
        while syntax.digit(str.byte_at(fmt, i)) {
            i += 1
        }
        let width = str.parse_i64_or(str.slice(fmt, a, i), 0)
        var prec = 6
        if str.byte_at(fmt, i) == 46 {
            i += 1
            let b = i
            while syntax.digit(str.byte_at(fmt, i)) {
                i += 1
            }
            prec = str.parse_i64_or(str.slice(fmt, b, i), 0)
        }
        let mode = str.from_byte(str.byte_at(fmt, i))
        i += 1
        var s = ""
        if mode == "s" {
            s = real(x, "g", 6, false)
        } else if mode == "d" || mode == "i" {
            s = str.from_i64(num.trunc(x))
        } else if mode != "" && str.contains("eEfFgGaA", mode) {
            s = real(x, mode, prec, false)
        } else {
            break
        }
        if width > 0 && width <= 1000000 {
            s = str.pad_left(s, width, " ")
        }
        out.push_str(s)
    }
    out.to_str()
}

pub fn text(v: str, fmt: str) -> str {
    if v == "" {
        return ""
    }
    if str.byte_at(v, 0) != 110 {
        return raw(v)
    }
    let x = num(v)
    if x == 0.0 {
        return "0"
    }
    if !num.finite(x) {
        if !(x == x) && str.starts_with(v, "n-") {
            return "-nan"
        }
        let s = num.repr(x)
        if str.starts_with(s, "-") {
            return s
        }
        return "+" + s
    }
    if x >= 9223372036854775808.0 || x < (0.0 - 9223372036854775808.0) {
        return real(x, "g", 30, false)
    }
    let i = x as i64
    if x == (i as f64) {
        return str.from_i64(i)
    }
    if fmt == "%.6g" {
        return real(x, "g", 6, false)
    }
    custom(x, fmt)
}

pub fn power(a: f64, b: f64) -> f64 {
    var n = num.trunc(b)
    var y = 1.0
    var z = a
    if b != (n as f64) {
        return builtins.exponential(b * builtins.logarithm(a))
    }
    if n < 0 {
        z = 1.0 / z
        if n == (1 << 63) {
            n += 1
            y = z
        }
        n = 0 - n
    }
    while n > 0 {
        if (n & 1) == 1 {
            y = y * z
        }
        z = z * z
        n = n >> 1
    }
    y
}
