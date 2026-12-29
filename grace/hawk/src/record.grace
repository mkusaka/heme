use std.str
use std.sys
use syntax
use regex_ere
use casing

pub fn utf8(posix: bool) -> bool {
    var lang = sys.env("LC_ALL")
    if lang == "" {
        lang = sys.env("LC_CTYPE")
    }
    if lang == "" {
        lang = sys.env("LANG")
    }
    if lang == "" {
        return !posix
    }
    lang = str.to_lower(lang)
    str.contains(lang, "utf8") || str.contains(lang, "utf-8") || str.contains(lang, "utf_8")
}

pub fn step(s: str, i: i64, utf: bool) -> i64 {
    let c = str.byte_at(s, i)
    if c == 192 {
        return 2
    }
    if !utf || c < 194 || c > 244 {
        return 1
    }
    var k = 2
    if c >= 224 {
        k = 3
    }
    if c >= 240 {
        k = 4
    }
    // Overlong encodings, surrogates and scalars beyond U+10FFFF are
    // malformed. As in Blood, preserve them one byte at a time.
    let second = str.byte_at(s, i + 1)
    if (c == 224 && second < 160) || (c == 237 && second >= 160) || (c == 240 && second < 144) || (c == 244 && second >= 144) { return 1 }
    for j in 1..k {
        let d = str.byte_at(s, i + j)
        if d < 128 || d > 191 {
            return 1
        }
    }
    k
}

pub fn case_map(s: str, upper: bool, utf: bool) -> str {
    if !utf {
        if upper {
            return str.to_upper(s)
        }
        return str.to_lower(s)
    }
    let n = str.len(s)
    var i = 0
    var b = Bytes.with_capacity(n)
    while i < n {
        let k = step(s, i, true)
        var c = str.byte_at(s, i)
        if c == 192 || (k == 1 && c >= 128) {
            b.push_str(str.slice(s, i, i + k))
            i += k
            continue
        }
        if k > 1 {
            c = c & (127 >> k)
            for j in 1..k {
                c = c * 64 + (str.byte_at(s, i + j) & 63)
            }
        }
        if upper {
            c = casing.upper(c)
        } else {
            c = casing.lower(c)
        }
        syntax.codepoint(mut b, c)
        i += k
    }
    b.to_str()
}

pub fn length(s: str, utf: bool) -> i64 {
    let n = str.len(s)
    var i = 0
    var k = 0
    while i < n {
        i += step(s, i, utf)
        k += 1
    }
    k
}

pub fn substr(s: str, start: i64, count: i64, utf: bool) -> str {
    let n = str.len(s)
    var i = 0
    var k = 1
    while i < n && k < start {
        i += step(s, i, utf)
        k += 1
    }
    let a = i
    k = 0
    while i < n && k < count {
        i += step(s, i, utf)
        k += 1
    }
    str.slice(s, a, i)
}

pub fn options(utf: bool) -> str {
    if utf {
        "ls"
    } else {
        "bls"
    }
}

fn space(c: i64) -> bool {
    c == 32 || c == 9 || c == 10
}

pub fn split(s: str, fs: str, utf: bool, para: bool) -> StrVec {
    var fields = StrVec.new()
    let n = str.len(s)
    if n == 0 {
        return fields
    }
    var i = 0
    if fs == " " {
        while i < n {
            while i < n && space(str.byte_at(s, i)) {
                i += 1
            }
            let a = i
            while i < n && !space(str.byte_at(s, i)) {
                i += 1
            }
            if i > a {
                fields.push(str.slice(s, a, i))
            }
        }
    } else if fs == "" {
        while i < n {
            let a = i
            i += step(s, i, utf)
            fields.push(str.slice(s, a, i))
        }
    } else if length(fs, utf) == 1 {
        while true {
            var j = str.find_from(s, fs, i)
            if para {
                let k = str.find_from(s, "\n", i)
                if k >= 0 && (j < 0 || k < j) {
                    j = k
                }
            }
            if j < 0 {
                fields.push(str.slice(s, i, n))
                break
            }
            fields.push(str.slice(s, i, j))
            i = j + str.len(fs)
        }
    } else {
        let r = regex_ere.compile(fs, utf, para)
        let t = syntax.decode(s)
        let offsets = regex_ere.boundaries(s, t)
        var a = 0
        while i < n {
            let hit = regex_ere.find_encoded(r, t, i, offsets)
            if hit.len() == 0 {
                break
            }
            if hit[1] == hit[0] {
                i = hit[0] + 1
                continue
            }
            fields.push(str.slice(s, a, hit[0]))
            a = hit[1]
            i = a
        }
        fields.push(str.slice(s, a, n))
    }
    fields
}

pub fn next_record(s: str, mut pos: i64, rs: str, posix: bool, utf: bool) -> str {
    let n = str.len(s)
    var i = pos
    if rs == "" {
        while i < n && str.byte_at(s, i) == 10 {
            i += 1
        }
        if i >= n {
            pos = n
            return ""
        }
        var j = str.find_from(s, "\n\n", i)
        if j < 0 {
            j = n
            if str.byte_at(s, n - 1) == 10 {
                j -= 1
            }
        }
        pos = j + 2
        return "s" + str.slice(s, i, j)
    }
    if !posix && length(rs, utf) > 1 {
        let r = regex_ere.compile(rs, utf, false)
        let t = syntax.decode(s)
        let offsets = regex_ere.boundaries(s, t)
        var k = i
        while k < n {
            let h = regex_ere.find_encoded(r, t, k, offsets)
            if h.len() == 0 {
                break
            }
            if h[1] > h[0] {
                pos = h[1]
                return "s" + str.slice(s, i, h[0])
            }
            k = h[0] + 1
        }
    } else {
        let d = str.slice(rs, 0, step(rs, 0, utf))
        let j = str.find_from(s, d, i)
        if j >= 0 {
            pos = j + str.len(d)
            return "s" + str.slice(s, i, j)
        }
    }
    pos = n
    "s" + str.slice(s, i, n)
}
