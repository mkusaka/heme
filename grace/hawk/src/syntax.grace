use std.str

pub fn digit(c: i64) -> bool {
    c >= 48 && c <= 57
}

pub fn alpha(c: i64) -> bool {
    c == 95 || (c >= 65 && c <= 90) || (c >= 97 && c <= 122)
}

pub fn ident(s: str) -> bool {
    if !alpha(str.byte_at(s, 0)) {
        return false
    }
    for i in 1..str.len(s) {
        let c = str.byte_at(s, i)
        if !alpha(c) && !digit(c) {
            return false
        }
    }
    true
}

pub fn member(s: str, list: str) -> bool {
    s != "" && str.contains(" " + list + " ", " " + s + " ")
}

pub fn builtin(s: str) -> bool {
    member(s, "length substr index split match sub gsub sprintf sin cos atan2 exp log sqrt int rand srand tolower toupper system close fflush")
}

pub fn special(s: str) -> bool {
    member(s, "FS RS OFS ORS OFMT CONVFMT SUBSEP NR NF FNR RSTART RLENGTH FILENAME ARGC ARGV ENVIRON")
}

pub fn number_end(s: str, a: i64) -> i64 {
    var i = a
    while digit(str.byte_at(s, i)) {
        i += 1
    }
    if str.byte_at(s, i) == 46 {
        i += 1
        while digit(str.byte_at(s, i)) {
            i += 1
        }
    }
    if (str.byte_at(s, i) | 32) == 101 {
        var j = i + 1
        if str.byte_at(s, j) == 43 || str.byte_at(s, j) == 45 {
            j += 1
        }
        if digit(str.byte_at(s, j)) {
            while digit(str.byte_at(s, j)) {
                j += 1
            }
            i = j
        }
    }
    i
}

// Escape NUL and the escape byte in strings used as map keys and values.
pub fn put(mut b: Bytes, c: i64) {
    if c == 0 || c == 192 {
        b.push(192)
        b.push(1 + c / 192)
    } else {
        b.push(c)
    }
}

pub fn encode(b: Bytes) -> str {
    if b.find_byte(0, 0) < 0 && b.find_byte(192, 0) < 0 {
        return b.to_str()
    }
    var out = Bytes.with_capacity(b.len())
    for i in 0..b.len() {
        put(mut out, b[i])
    }
    out.to_str()
}

pub fn decode(s: str) -> Bytes {
    if !str.contains(s, str.from_byte(192)) {
        return Bytes.from_str(s)
    }
    var b = Bytes.new()
    var i = 0
    while i < str.len(s) {
        let c = str.byte_at(s, i)
        i += 1
        if c == 192 {
            b.push((str.byte_at(s, i) - 1) * 192)
            i += 1
        } else {
            b.push(c)
        }
    }
    b
}

pub fn codepoint(mut b: Bytes, c: i64) {
    if c < 128 || c > 1114111 || (c >= 55296 && c <= 57343) {
        put(mut b, c & 255)
        return
    }
    if c < 2048 {
        b.push(192 + (c >> 6))
    } else {
        if c < 65536 {
            b.push(224 + (c >> 12))
        } else {
            b.push(240 + (c >> 18))
            b.push(128 + ((c >> 12) & 63))
        }
        b.push(128 + ((c >> 6) & 63))
    }
    b.push(128 + (c & 63))
}

pub fn unescape(s: str) -> str {
    escapes(s, false)
}

pub fn escapes(s: str, keep: bool) -> str {
    var b = Bytes.new()
    var i = 0
    let n = str.len(s)
    while i < n {
        var c = str.byte_at(s, i)
        i += 1
        if c == 92 && i < n {
            c = str.byte_at(s, i)
            i += 1
            if c >= 48 && c <= 55 {
                c -= 48
                var k = 0
                while k < 2 && str.byte_at(s, i) >= 48 && str.byte_at(s, i) <= 55 {
                    c = c * 8 + str.byte_at(s, i) - 48
                    i += 1
                    k += 1
                }
                c = c & 255
            } else if c == 120 || c == 117 {
                var k = 0
                var v = 0
                var limit = 2
                if c == 117 {
                    limit = 8
                }
                while k < limit && i < n {
                    let d = str.find("0123456789abcdef", str.to_lower(str.from_byte(str.byte_at(s, i))))
                    if d < 0 {
                        break
                    }
                    v = v * 16 + d
                    i += 1
                    k += 1
                }
                if k > 0 {
                    if c == 117 {
                        codepoint(mut b, v)
                        continue
                    }
                    c = v
                }
            } else {
                if keep && !str.contains("abfnrtv\\\"/", str.from_byte(c)) {
                    b.push(92)
                }
                c = match c {
                    110 => 10, 116 => 9, 114 => 13, 98 => 8, 102 => 12, 118 => 11, 97 => 7, _ => c
                }
            }
        }
        put(mut b, c)
    }
    b.to_str()
}

pub fn precedence(op: str) -> i64 {
    if member(op, "= += -= *= /= %= ^=") {
        return 1
    }
    if op == "?" {
        return 2
    }
    if op == "||" {
        return 3
    }
    if op == "&&" {
        return 4
    }
    if op == "in" {
        return 5
    }
    if op == "~" || op == "!~" {
        return 6
    }
    if member(op, "< > <= >= == !=") {
        return 7
    }
    if op == "|" {
        return 8
    }
    if op == "+" || op == "-" {
        return 10
    }
    if member(op, "* / %") {
        return 11
    }
    if op == "^" {
        return 13
    }
    if op == "++" || op == "--" {
        return 14
    }
    0
}
