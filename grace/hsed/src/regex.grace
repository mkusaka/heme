// Ordered Thompson machine. Indices, rather than references, survive arena growth.
// Header: cursor, flags, captures, error, from, to, entry, contextual, root,
// name list, longest, word, UCP, prefix byte+1, byte stepping, program base,
// ordered find, min length, Unicode nonboundary, literal prefix PC/length/full.
// Nodes: opcode, a, b, c, d, flags. Zero denotes the empty expression.
use std.str
use std.simd.{u8x32}
use std.bits
use ucd

fn byte(p: Bytes, i: i64) -> i64 {
    if i < 0 || i >= p.len() { return -1 }
    p[i]
}
fn width(x: i64) -> i64 {
    if x < 128 { return 1 }
    if x < 2048 { return 2 }
    if x < 65536 { return 3 }
    4
}
fn scalar(t: Bytes, i: i64, end: i64) -> i64 {
    if i < 0 || i >= end { return -1 }
    let b = t[i]
    if b < 128 { return b }
    if b < 194 || b > 244 { return -1 }
    var n = 2
    if b >= 240 { n = 4 } else if b >= 224 { n = 3 }
    if i+n > end { return -1 }
    var x = b & (127 >> n)
    for j in 1..n {
        let y = t[i+j]
        if y < 128 || y > 191 { return -1 }
        x = x*64 + y-128
    }
    if width(x) != n || x > 1114111 || (x >= 55296 && x <= 57343) { return -1 }
    x
}
fn digit(x: i64) -> bool { x >= 48 && x <= 57 }
fn alpha(x: i64) -> bool { (x | 32) >= 97 && (x | 32) <= 122 }
fn ident(x: i64) -> bool { alpha(x) || digit(x) || x == 95 }
fn space(x: i64) -> bool { x == 32 || (x >= 9 && x <= 13) }
fn word(x: i64, f: i64) -> bool {
    if x < 128 { return ident(x) }
    (f & 8) != 0 && ucd.has(-1,x)
}
fn node(mut r: Vec[i64], op: i64, a: i64, b: i64, c: i64, d: i64) -> i64 {
    let i = r.len()
    let f = r[1]
    r.push(op); r.push(a); r.push(b); r.push(c); r.push(d); r.push(f)
    i
}
fn fail(mut r: Vec[i64], code: i64, a: i64, b: i64) -> i64 {
    if r[3] == 0 { r[3] = code; r[4] = a; r[5] = b }
    0
}
pub fn error(r: Vec[i64]) -> str {
    match r[3] {
        0 => "", 1 => "an unclosed character class", 2 => "a repetition bound needs `}`",
        3 => "a repetition bound needs a number", 4 => "a group needs `)`", 5 => "groups nest too deep",
        6 => "an unknown escape", 7 => "`(?=...)` is refused; only `(?!X)` with one symbol",
        8 => "an unknown group prefix is refused", 9 => "an assertion may name one class or scalar, no more",
        10 => "dangling flag negation `-`", 11 => "flag negation `-` may appear only once",
        12 => "lookbehind is refused", 13 => "unknown POSIX character class",
        14 => "Unicode scalar is not allowed in byte class under `(?-u)`",
        15 => "Unicode property escape is not allowed under `(?-u)`",
        16 => "this escape is refused; only classes, `$` and `(?!X)` are read",
        17 => "only `i`, `m`, `R`, `s`, `u`, `x` and `U` are flags here",
        18 => "a capture group name needs `>`", 19 => "invalid capture group name",
        20 => "a capture group name may not be empty", 21 => "duplicate capture group name",
        22 => "only `(?P<name>...)` is supported here", 23 => "no Unicode property or script is called that",
        24 => "duplicate flag", 25 => "a class range needs one scalar on each side, in order",
        26 => "braced hex escape needs one or more hexadecimal digits", 27 => "an unmatched `)`",
        28 => "a repetition has nothing before it to repeat", 29 => "hex escape names a UTF-16 surrogate",
        30 => "hex escape names a scalar past U+10FFFF", 31 => "a property is a single letter or `{name}`",
        32 => "a property needs `}`", 33 => "hex escape needs 4 hexadecimal digits",
        34 => "hex escape needs 2 hexadecimal digits", 35 => "a repetition bound ends before it starts",
        36 => "a repetition bound has nothing before it to repeat", 37 => "hex escape needs 8 hexadecimal digits",
        38 => "number too big in {} quantifier", 39 => "program expansion exceeds Grace limit",
        40 => "character classes nest too deep", 42 => "the pattern exceeds the 2097152 node budget", _ => "unsupported pattern"
    }
}
fn skip(mut r: Vec[i64], p: Bytes) {
    if (r[1] & 16) == 0 { return }
    while r[0] < p.len() {
        let x = scalar(p,r[0],p.len())
        if x == 35 {
            while r[0] < p.len() && byte(p,r[0]) != 10 { r[0] += 1 }
        } else if space(x) || (x >= 128 && ucd.has(-3,x)) { r[0] += width(x) } else { break }
    }
}
fn eat(mut r: Vec[i64], p: Bytes, x: i64) -> bool {
    if byte(p,r[0]) != x { return false }
    r[0] += 1
    true
}
fn flag(x: i64) -> i64 {
    match x { 105 => 1, 109 => 2, 115 => 4, 117 => 8, 120 => 16, 85 => 32, 82 => 64, _ => 0 }
}
fn flags(mut r: Vec[i64], p: Bytes) {
    var seen = 0
    var neg = -1
    while r[3] == 0 {
        let i = r[0]
        let c = byte(p,i)
        if c == 41 || c == 58 {
            if neg == i-1 { fail(mut r,10,i-1,i) }
            break
        }
        let bit = flag(c)
        if c == 45 {
            if neg >= 0 { fail(mut r,11,i,i+1) }
            neg = i
        } else if bit == 0 { fail(mut r,17,i,i+width(scalar(p,i,p.len()))) }
        else if (seen & bit) != 0 { fail(mut r,24,i,i+1) }
        else {
            seen = seen | bit
            if neg < 0 { r[1] = r[1] | bit } else { r[1] = r[1] & (127-bit) }
        }
        r[0] += 1
    }
}
// Set expressions are kept as predicate trees; ranges are inclusive.
fn rangeNode(mut r: Vec[i64], lo: i64, hi: i64) -> i64 { node(mut r,1,lo,hi,0,0) }
fn invert(mut r: Vec[i64], a: i64, neg: bool) -> i64 {
    if neg { return node(mut r,2,a,0,0,0) }
    a
}
fn posix(s: str) -> i64 {
    let names = str.split("digit space word ascii lower upper graph print alnum alpha blank cntrl punct xdigit"," ")
    for i in 0..14 { if str.eq(names.get(i),s) { return i+1 } }
    0
}
fn classTest(k: i64, x: i64, uni: bool) -> bool {
    if uni {
        if k == 1 { return ucd.has(-2,x) }
        if k == 2 { return ucd.has(-3,x) }
        if k == 3 { return word(x,8) }
        if k == 5 { return ucd.has(2,x) }
        if k == 6 { return ucd.has(1,x) }
        if k == 9 { return ucd.has(1823,x) }
        if k == 10 { return ucd.has(31,x) }
        if k == 11 { return x == 9 || ucd.has(4194304,x) }
        if k == 12 { return ucd.has(33554432,x) }
        if k == 13 && ucd.has(260096,x) { return true }
        if k == 7 || k == 8 { return !ucd.has(788529152,x) && (!ucd.has(-3,x) || (k == 8 && ucd.has(4194304,x))) }
    }
    if x >= 128 { return false }
    match k {
        1 => digit(x), 2 => space(x), 3 => ident(x), 4 => true,
        5 => x >= 97 && x <= 122, 6 => x >= 65 && x <= 90,
        7 => x >= 33 && x < 127, 8 => x >= 32 && x < 127,
        9 => alpha(x) || digit(x), 10 => alpha(x), 11 => x == 9 || x == 32,
        12 => x < 32 || x == 127, 13 => x > 32 && x < 127 && !alpha(x) && !digit(x),
        _ => digit(x) || ((x | 32) >= 97 && (x | 32) <= 102)
    }
}
pub fn holds(r: Vec[i64], n: i64, x: i64) -> bool {
    if n == 0 || x < 0 { return false }
    let k = r[n]
    let a = r[n+1]
    let b = r[n+2]
    let f = r[n+5]
    if k == 1 {
        if x >= a && x <= b { return true }
        if (f & 1) == 0 { return false }
        if (f & 8) == 0 && x >= 128 { return false }
        let y = ucd.fold(x)
        if a == b { return y == ucd.fold(a) }
        if y >= a && y <= b { return true }
        if y >= 97 && y <= 122 && y-32 >= a && y-32 <= b { return true }
        return y >= ucd.fold(a) && y <= ucd.fold(b)
    }
    if k == 2 { return !holds(r,a,x) }
    if k == 3 { return holds(r,a,x) || holds(r,b,x) }
    if k == 4 { return holds(r,a,x) && holds(r,b,x) }
    if k == 5 { return holds(r,a,x) && !holds(r,b,x) }
    if k == 6 { return holds(r,a,x) != holds(r,b,x) }
    if k == 7 {
        if (f & 1) != 0 {
            let y = ucd.fold(x)
            if a == 5 || a == 6 { return classTest(5,y,b!=0) || classTest(6,y,b!=0) }
            if (f&8) != 0 && classTest(a,y,b!=0) { return true }
        }
        return classTest(a,x,b!=0)
    }
    if k == 8 {
        if ucd.has(a,x) { return true }
        if (f&1) == 0 { return false }
        if a == 1 || a == 2 { return ucd.has(7,x) }
        return ucd.has(a,ucd.fold(x)) || (b != 0 && (ucd.has(b,x) || ucd.has(4,x)))
    }
    (f & 4) != 0 || (x != 10 && (x != 13 || (f & 64) == 0))
}
fn property(mut r: Vec[i64], p: Bytes, start: i64, negative: bool) -> i64 {
    var neg = negative
    var raw = Bytes.new()
    skip(mut r,p)
    if eat(mut r,p,123) {
        while r[0] < p.len() && byte(p,r[0]) != 125 {
            let c = byte(p,r[0])
            r[0] += 1
            if c == 94 || c == 33 { neg = !neg }
            else if c == 58 { raw.push(61) }
            else if c == 35 && (r[1]&16) != 0 { while r[0] < p.len() && byte(p,r[0]) != 10 { r[0] += 1 } }
            else if c != 95 && c != 45 && !space(c) { raw.push(c) }
        }
        if !eat(mut r,p,125) { return fail(mut r,32,start,r[0]) }
    } else {
        if !alpha(byte(p,r[0])) { return fail(mut r,31,start,r[0]) }
        raw.push(byte(p,r[0])); r[0] += 1
    }
    if (r[1] & 8) == 0 { return fail(mut r,15,start,r[0]) }
    var s = str.to_lower(raw.to_str())
    let eq = str.find(s,"=")
    if eq >= 0 {
        let key = str.slice(s,0,eq)
        let v = str.slice(s,eq+1,str.len(s))
        if str.eq(key,"scx") || str.eq(key,"scriptextensions") { s = "scx=" + v }
        else if str.eq(key,"sc") || str.eq(key,"script") { s = "sc=" + v }
        else if str.eq(key,"gc") || str.eq(key,"generalcategory") { s = v }
    }
    var id = ucd.property(s)
    if id == 0 && str.starts_with(s,"is") { id = ucd.property(str.slice(s,2,str.len(s))) }
    if id == 0 || id == 134217728 { return fail(mut r,23,start,r[0]) }
    var twin = 0
    if str.eq(s,"uppercase") || str.eq(s,"upper") { twin = ucd.property("lowercase") }
    if str.eq(s,"lowercase") || str.eq(s,"lower") { twin = ucd.property("uppercase") }
    let item = node(mut r,8,id,twin,0,0)
    invert(mut r,item,neg)
}
fn escape(mut r: Vec[i64], p: Bytes, inside: bool) -> i64 {
    let start = r[0]
    r[0] += 1
    let b = byte(p,r[0])
    if b < 0 { return fail(mut r,6,start,r[0]) }
    r[0] += 1
    if b>=49 && b<=57 && r[10]!=0 && !inside {
        r[12]=2
        return node(mut r,10,1000+b-48,0,0,0)
    }
    let lower = b | 32
    if lower == 112 { return property(mut r,p,start,b==80) }
    if lower == 100 || lower == 115 || lower == 119 {
        let kind = match lower { 100 => 1, 115 => 2, _ => 3 }
        let n = node(mut r,7,kind,r[1]&8,0,0)
        return invert(mut r,n,b<97)
    }
    if b == 65 || b == 122 || b == 90 || lower == 121 || lower == 98 || b == 60 || b == 62 {
        if inside || b == 90 || lower == 121 { return fail(mut r,16,start,r[0]) }
        var kind = b
        if b == 98 && byte(p,r[0]) == 123 {
            let end = p.find_byte(125,r[0])
            if end > r[0] {
                let s = p.slice_str(r[0]+1,end-r[0]-1)
                if str.eq(s,"start") { kind = 60 }
                if str.eq(s,"end") { kind = 62 }
                if str.eq(s,"start-half") { kind = 1 }
                if str.eq(s,"end-half") { kind = 2 }
                if kind != 98 { r[0] = end+1 }
            }
        }
        return node(mut r,10,kind,0,0,0)
    }
    var x = match b { 97 => 7, 110 => 10, 114 => 13, 116 => 9, 102 => 12, 118 => 11, 48 => 0, _ => b }
    var raw = false
    if b == 120 || lower == 117 {
        let size = match b { 120 => 2, 117 => 4, _ => 8 }
        skip(mut r,p)
        let brace = eat(mut r,p,123)
        raw = !brace && b == 120
        let first = r[0]
        skip(mut r,p)
        x = 0
        var count = 0
        while brace || count < size {
            let c = byte(p,r[0])
            var v = c-48
            if !digit(c) {
                if (c|32) < 97 || (c|32) > 102 { break }
                v = (c|32)-87
            }
            x = x*16+v
            r[0] += 1; count += 1
            if x > 1114111 { return fail(mut r,30,first,r[0]) }
            skip(mut r,p)
        }
        if brace {
            if count == 0 || !eat(mut r,p,125) { return fail(mut r,26,first,r[0]+1) }
        } else if count != size {
            let code = match size { 2 => 34, 4 => 33, _ => 37 }
            return fail(mut r,code,first,r[0]+width(scalar(p,r[0],p.len())))
        }
        if x >= 55296 && x <= 57343 { return fail(mut r,29,first,r[0]) }
    } else if x == b && (digit(b) || alpha(b) || b >= 128) { return fail(mut r,6,start,r[0]) }
    if inside && x >= 128 && !raw && (r[1]&8) == 0 { return fail(mut r,14,start,r[0]) }
    let n = rangeNode(mut r,x,x)
    if x >= 128 && !raw { r[n+5] = r[n+5] | 8 }
    n
}
fn item(mut r: Vec[i64], p: Bytes, depth: i64) -> i64 {
    let i = r[0]
    if byte(p,i) == 92 { return escape(mut r,p,depth>0) }
    if byte(p,i) == 91 {
        if depth > 0 && byte(p,i+1) == 58 {
            var j = i+2
            let neg = byte(p,j) == 94
            if neg { j += 1 }
            let start = j
            while j < p.len() && p[j] != 58 && p[j] != 91 && p[j] != 93 && p[j] != 10 { j += 1 }
            if byte(p,j) == 58 && byte(p,j+1) == 93 {
                let k = posix(p.slice_str(start,j-start))
                if k == 0 { return fail(mut r,13,i,j+2) }
                r[0] = j+2
                let a = node(mut r,7,k,r[12]*(r[1]&8),0,0)
                return invert(mut r,a,neg)
            }
        }
        return bracket(mut r,p,depth+1)
    }
    let x = scalar(p,i,p.len())
    if x < 0 { return fail(mut r,6,i,i+1) }
    r[0] += width(x)
    if depth > 0 && x >= 128 && (r[1]&8) == 0 { return fail(mut r,14,i,r[0]) }
    let n = rangeNode(mut r,x,x)
    if x >= 128 && (r[1]&8) == 0 { r[n+5] = (r[n+5] | 8)&126 }
    n
}
fn bracket(mut r: Vec[i64], p: Bytes, depth: i64) -> i64 {
    let start = r[0]
    if depth > 32 { return fail(mut r,40,start,start+1) }
    r[0] += 1
    skip(mut r,p)
    let neg = eat(mut r,p,94)
    var acc = 0
    var cur = 0
    var op = 3
    var first = true
    skip(mut r,p)
    while eat(mut r,p,45) {
        if first { cur = rangeNode(mut r,45,45) }
        first = false
        skip(mut r,p)
    }
    while r[3] == 0 {
        skip(mut r,p)
        let c = byte(p,r[0])
        if c < 0 { return fail(mut r,1,start,r[0]) }
        if !first && eat(mut r,p,93) {
            if op != 3 { cur = node(mut r,op,acc,cur,0,0) }
            return invert(mut r,cur,neg)
        }
        first = false
        if (c == 38 || c == 45 || c == 126) && byte(p,r[0]+1) == c {
            if op == 3 { acc = cur } else { acc = node(mut r,op,acc,cur,0,0) }
            op = match c { 38 => 4, 45 => 5, _ => 6 }
            cur = 0; r[0] += 2
            continue
        }
        var a = item(mut r,p,depth)
        if r[3] != 0 { return 0 }
        skip(mut r,p)
        let dash = r[0]
        var endpoint = dash
        if c != 91 && eat(mut r,p,45) {
            skip(mut r,p)
            endpoint = r[0]
            r[0] = dash
        }
        if endpoint != dash && byte(p,endpoint) != 45 && byte(p,endpoint) != 93 {
            r[0] = endpoint
            if r[a] != 1 { return fail(mut r,25,dash,dash+1) }
            if r[0] >= p.len() { return fail(mut r,1,start,r[0]) }
            let b = item(mut r,p,depth)
            if b == 0 || byte(p,endpoint) == 91 || r[b] != 1 || r[b+1] < r[a+1] { return fail(mut r,25,dash,r[0]) }
            r[a+2] = r[b+1]
        }
        if cur == 0 { cur = a } else { cur = node(mut r,3,cur,a,0,0) }
    }
    0
}
fn nameIndex(r: Vec[i64], t: Bytes, lo: i64, hi: i64) -> i64 {
    var n = r[9]
    while n != 0 {
        if hi-lo == r[n+3] {
            var ok = true
            for j in lo..hi { if t[j] != r[n+6+j-lo] { ok = false; break } }
            if ok { return r[n+2] }
        }
        n = r[n+1]
    }
    -1
}
pub fn capture_index(r: Vec[i64], name: Bytes) -> i64 {
    nameIndex(r,name,0,name.len())
}
fn captureName(mut r: Vec[i64], p: Bytes, open: i64) -> i64 {
    let start = r[0]
    let end = p.find_byte(62,start)
    if end < 0 { return fail(mut r,18,open,p.len()) }
    if end == start { return fail(mut r,20,open,end+1) }
    var j = start
    while j < end {
        let x = scalar(p,j,end)
        if !alpha(x) && x != 95 && !(x >= 128 && ucd.has(31,x)) && !(j > start && (digit(x) || x == 46 || x == 91 || x == 93 || (x >= 128 && ucd.has(1792,x)))) { return fail(mut r,19,start,end) }
        j += width(x)
    }
    if nameIndex(r,p,start,end) >= 0 { return fail(mut r,21,start,end) }
    let n = node(mut r,20,r[9],r[2]+1,end-start,0)
    r[9] = n
    for i in start..end { r.push(p[i]) }
    r[0] = end+1
    n
}
fn group(mut r: Vec[i64], p: Bytes, depth: i64) -> i64 {
    let start = r[0]
    if depth >= 31 { return fail(mut r,5,start,start+1) }
    r[0] += 1
    let outer = r[1]
    var capture = true
    var ahead = false
    if eat(mut r,p,63) {
        capture = false
        let c = byte(p,r[0])
        if c == 61 { return fail(mut r,7,start,r[0]+1) }
        if c == 33 { ahead = true; r[0] += 1 }
        else if c == 60 || c == 80 {
            if c == 80 { r[0] += 1; if byte(p,r[0]) != 60 { return fail(mut r,22,start,r[0]+1) } }
            r[0] += 1
            if byte(p,r[0]) == 61 || byte(p,r[0]) == 33 { return fail(mut r,12,start,r[0]+1) }
            captureName(mut r,p,start)
            capture = true
        } else if c == 58 { r[0] += 1 }
        else if flag(c) != 0 || c == 45 {
            flags(mut r,p)
            if eat(mut r,p,41) { return 0 }
            r[0] += 1
        } else { return fail(mut r,8,start,r[0]+1) }
    }
    var id = 0
    if capture { r[2] += 1; id = r[2] }
    let sub = expr(mut r,p,depth+1)
    if !eat(mut r,p,41) { return fail(mut r,4,start,r[0]) }
    r[1] = outer
    if ahead {
        if sub == 0 || r[sub] > 9 { return fail(mut r,9,start,r[0]) }
        return node(mut r,10,33,sub,0,0)
    }
    if capture { return node(mut r,14,sub,id,0,0) }
    sub
}
fn boundSpace(mut r: Vec[i64], p: Bytes) {
    skip(mut r,p)
    while r[0] < p.len() {
        let x = scalar(p,r[0],p.len())
        if !space(x) && !(x >= 128 && ucd.has(-3,x)) { break }
        r[0] += width(x)
    }
}
fn number(mut r: Vec[i64], p: Bytes) -> i64 {
    let start = r[0]
    var v = 0
    while digit(byte(p,r[0])) {
        v = v*10+byte(p,r[0])-48
        if v > 4294967295 { return fail(mut r,38,start,r[0]+1) }
        r[0] += 1
        skip(mut r,p)
    }
    v
}
fn quantify(mut r: Vec[i64], p: Bytes, atom: i64) -> i64 {
    var a = atom
    while r[3] == 0 {
        skip(mut r,p)
        let start = r[0]
        var lo = 0
        var hi = -1
        if eat(mut r,p,43) { lo = 1 }
        else if eat(mut r,p,63) { hi = 1 }
        else if eat(mut r,p,123) {
            boundSpace(mut r,p)
            let first = r[0]
            lo = number(mut r,p)
            let empty = first == r[0]
            boundSpace(mut r,p)
            if empty && (byte(p,r[0]) == 44 || byte(p,r[0]) == 125) { return fail(mut r,3,start,r[0]+1) }
            if eat(mut r,p,44) {
                skip(mut r,p)
                if byte(p,r[0]) != 125 {
                    boundSpace(mut r,p)
                    if !digit(byte(p,r[0])) { return fail(mut r,3,start,r[0]) }
                    hi = number(mut r,p)
                    boundSpace(mut r,p)
                }
            } else { hi = lo }
            if !eat(mut r,p,125) { return fail(mut r,2,start,r[0]) }
            if hi >= 0 && hi < lo { return fail(mut r,35,start,r[0]) }
        } else if !eat(mut r,p,42) { break }
        skip(mut r,p)
        var lazy = (r[1]>>5)&1
        if eat(mut r,p,63) { lazy = 1-lazy }
        if lazy != 0 { r[16] = 1 }
        if a != 0 { a = node(mut r,13,a,lo,hi,lazy) }
    }
    a
}
fn expr(mut r: Vec[i64], p: Bytes, depth: i64) -> i64 {
    var alt = -1
    var seq = 0
    while r[3] == 0 {
        skip(mut r,p)
        let i = r[0]
        let b = byte(p,i)
        if b == -1 || b == 41 { break }
        if eat(mut r,p,124) {
            if alt < 0 { alt = seq } else { alt = node(mut r,12,alt,seq,0,0) }
            seq = 0
            continue
        }
        var n = 0
        if b == 40 { n = group(mut r,p,depth) }
        else if b == 42 || b == 43 || b == 63 { return fail(mut r,28,i,i+1) }
        else if b == 123 { return fail(mut r,36,i,i+1) }
        else if b == 46 { r[0] += 1; n = node(mut r,9,0,0,0,0) }
        else if b == 94 || b == 36 {
            if (r[1]&2) != 0 { r[16] = 1 }
            r[0] += 1; n = node(mut r,10,b,0,0,0)
        }
        else { n = item(mut r,p,0) }
        n = quantify(mut r,p,n)
        if seq == 0 { seq = n } else if n != 0 { seq = node(mut r,11,seq,n,0,0) }
    }
    if alt < 0 { return seq }
    node(mut r,12,alt,seq,0,0)
}

// Compile backwards with a continuation PC. Take=21, split=22, save=23,
// guard=24, match=25. The two arms of split are in execution order.
fn emit(mut r: Vec[i64], n: i64, next: i64) -> i64 {
    if n == 0 || r[3] != 0 { return next }
    if r.len()-r[15] > 12582912 { return fail(mut r,42,0,r[0]) }
    let k = r[n]
    let a = r[n+1]
    let b = r[n+2]
    if k < 10 {
        if (r[n+5]&8) == 0 {
            for x in 128..256 {
                if holds(r,n,x) { r[14] = 1; r[16] = 1; r[22] = 1; break }
            }
        }
        return node(mut r,21,n,next,0,0)
    }
    if k == 10 {
        r[7] = 1
        if a == 66 && (r[n+5]&8) != 0 { r[18] = 1 }
        return node(mut r,24,n,next,0,0)
    }
    if k == 11 {
        let tail = emit(mut r,b,next)
        return emit(mut r,a,tail)
    }
    if k == 12 {
        let x = emit(mut r,a,next)
        let y = emit(mut r,b,next)
        return node(mut r,22,x,y,0,0)
    }
    if k == 14 {
        let close = node(mut r,23,b*2+1,next,0,0)
        let body = emit(mut r,a,close)
        return node(mut r,23,b*2,body,0,0)
    }
    var tail = next
    var required = b
    let hi = r[n+3]
    let lazy = r[n+4]
    if hi < 0 {
        let split = node(mut r,22,next,next,next,0)
        let body = emit(mut r,a,split)
        r[split+1+lazy] = body
        tail = split
        if b > 0 { tail = body; required -= 1 }
    } else {
        for j in b..hi {
            let body = emit(mut r,a,tail)
            if r[3] != 0 { return 0 }
            let split = node(mut r,22,next,next,0,0)
            r[split+1+lazy] = body
            tail = split
        }
    }
    for j in 0..required {
        tail = emit(mut r,a,tail)
        if r[3] != 0 { return 0 }
    }
    tail
}
// Compute either Blood's NFA budget or a lower bound on match length.
fn measure(r: Vec[i64], n: i64, cost: bool) -> i64 {
    if n == 0 { return 0 }
    let k = r[n]
    if k < 10 { return 1 }
    if k == 10 { if cost { return 1 }; return 0 }
    let a = measure(r,r[n+1],cost)
    if k == 14 { if cost { return a+2 }; return a }
    if k == 11 || k == 12 {
        let b = measure(r,r[n+2],cost)
        if k == 11 { return a+b }
        if cost { return a+b+1 }
        if a < b { return a }
        return b
    }
    let lo = r[n+2]
    let hi = r[n+3]
    if hi == 0 { return 0 }
    if a > 2097152 { return 2097153 }
    if !cost { return a*lo }
    var step = a
    if step == 0 { step = 1 }
    if hi < 0 { return (lo+1)*step+1 }
    lo*step+(hi-lo)*(step+1)
}
pub fn compile(p: Bytes, options: str) -> Vec[i64] {
    var r: Vec[i64] = Vec.zeroed(23)
    r[1] = 8
    for i in 0..str.len(options) {
        let c = str.byte_at(options,i)
        if c == 98 { r[1] = r[1]&119; r[14] = 1 }
        else if c == 119 { r[11] = 1 }
        else if c == 108 { r[10] = 1 }
        else if c == 112 { r[12] = 1 }
        else if flag(c) != 0 { r[1] = r[1] | flag(c) }
        else if c != 45 { fail(mut r,41,0,0) }
    }
    if p.len() > 8192 { fail(mut r,39,0,p.len()) }
    var root = expr(mut r,p,0)
    if r[0] < p.len() { fail(mut r,27,r[0],r[0]+1) }
    if r[11] != 0 {
        let l = node(mut r,10,1,0,0,0)
        let h = node(mut r,10,2,0,0,0)
        root = node(mut r,11,l,root,0,0)
        root = node(mut r,11,root,h,0,0)
    }
    let cost = measure(r,root,true)
    if cost > 2097152 { fail(mut r,42,0,p.len()) }
    r[17] = measure(r,root,false)
    if anchor(r,root) == 2 || cost > 16384 { r[16] = 1 }
    if (r[1]&8) == 0 || emptyWb(r,root) == 2 { r[14] = 1 }
    r[8] = root
    r[15] = r.len()
    let accept = node(mut r,25,0,0,0,0)
    // Delay very large mandatory unrolls until the subject is long enough.
    if r[3] == 0 && r[17] > 8192 { return r }
    let start = emit(mut r,root,accept)
    r[6] = start
    var pc = start
    while pc != 0 && r[pc] == 23 { pc = r[pc+2] }
    r[19] = pc
    while pc != 0 && r[pc] == 21 {
        let n = r[pc+1]
        if r[n] != 1 || r[n+1] != r[n+2] || r[n+1] >= 128 || (r[n+5]&1) != 0 { break }
        if r[20] == 0 { r[13] = r[n+1]+1 }
        r[20] += 1
        pc = r[pc+2]
    }
    if r[20] > 0 && r[pc] == 25 && r[2] == 0 { r[21] = 1 }
    if r[5] > p.len() { r[5] = p.len() }
    while r[5] < p.len() && (byte(p,r[5])&192) == 128 { r[5] += 1 }
    r
}
// A delayed mandatory unroll is shared by subsequent records as well.
pub fn ready(mut r: Vec[i64], length: i64) -> bool {
    if r[3] != 0 || length < r[17] { return false }
    if r[6] == 0 {
        let entry = emit(mut r,r[8],r[15])
        r[6] = entry
    }
    r[3] == 0 && r[6] != 0
}
fn anchor(r: Vec[i64], n: i64) -> i64 {
    if n == 0 { return 0 }
    let k = r[n]
    let a = r[n+1]
    if k == 10 && (a == 94 || a == 65) { return 1 }
    if k == 14 || k == 11 { return anchor(r,a) }
    if k == 12 {
        let x = anchor(r,a)
        if x != anchor(r,r[n+2]) { return 2 }
        return x
    }
    0
}
// 0 blocked, 1 empty, 2 empty through a byte-mode boundary.
fn emptyWb(r: Vec[i64], n: i64) -> i64 {
    if n == 0 { return 1 }
    let k = r[n]
    let a = r[n+1]
    if k < 10 { return 0 }
    if k == 10 {
        if (r[n+5]&8) == 0 && (a == 66 || a == 1 || a == 2) { return 2 }
        return 0
    }
    let x = emptyWb(r,a)
    if k == 14 { return x }
    if k == 13 {
        if r[n+3] == 0 || (r[n+2] == 0 && x == 0) { return 1 }
        return x
    }
    let y = emptyWb(r,r[n+2])
    if k == 11 && (x == 0 || y == 0) { return 0 }
    if x > y { return x }
    y
}
pub fn assertion(r: Vec[i64], n: i64, t: Bytes, begin: i64, at: i64, end: i64) -> bool {
    let k = r[n+1]
    let f = r[n+5]
    let prev = if at == begin { -1 } else { byte(t,at-1) }
    var after = -1
    if at < end { after = t[at] }
    if r[10]==2 {
        if k==65 || k==94 {return at==begin || prev==0}
        if k==122 || k==36 {return at==end || after==0}
    }
    if k == 65 { return at == begin }
    if k == 122 { return at == end }
    if k == 94 { return at == begin || ((f&2) != 0 && (prev == 10 || ((f&64) != 0 && prev == 13 && after != 10))) }
    if k == 36 { return at == end || ((f&2) != 0 && (after == 10 || ((f&64) != 0 && after == 13)) && !((f&64) != 0 && prev == 13 && after == 10)) }
    var before = prev
    if (f&8) != 0 {
        var j = at-1
        while j > 0 && at-j < 4 && (t[j]&192) == 128 { j -= 1 }
        before = scalar(t,j,at)
        if k == 1 && j+width(before) != at { before = -1 }
        after = scalar(t,at,end)
    }
    if k == 33 {
        let sub = r[n+2]
        if (r[sub+5]&8) == 0 {
            if at < end { after = t[at] }
        } else {
            after = scalar(t,at,end)
            if after < 0 && at < end && r[22] == 0 { return false }
        }
        return !holds(r,sub,after)
    }
    if (f&8) != 0 && ((k == 1 && at > 0 && before < 0) || (k == 2 && at < end && after < 0)) { return false }
    let a = word(before,f)
    let b = word(after,f)
    match k {
        1 => !a, 2 => !b, 60 => !a && b, 62 => a && !b, 98 => a != b,
        _ => a == b && (before >= 0 || at == begin) && (after >= 0 || at == end)
    }
}
// Per-position epsilon closure. Restore saves when exploring a lower priority arm.
fn add(r: Vec[i64], t: Bytes, at: i64, end: i64, start: i64, mut seen: Vec[i64], mut caps: Vec[i64], mut q: Vec[i64]) {
    enqueue(r,t,0,at,end,start,mut seen,mut caps,mut q)
}
pub fn enqueue(r: Vec[i64], t: Bytes, begin: i64, at: i64, end: i64, start: i64, mut seen: Vec[i64], mut caps: Vec[i64], mut q: Vec[i64]) {
    var pc = start
    while true {
        let k = r[pc]
        let a = r[pc+1]
        let b = r[pc+2]
        let idx = (pc-r[15])/6
        if seen[idx] == at+1 { return }
        if seen[idx] == -(at+1) { pc = r[pc+3]; continue }
        seen[idx] = at+1
        if k == 22 {
            if r[pc+3] != 0 { seen[idx] = -(at+1) }
            enqueue(r,t,begin,at,end,a,mut seen,mut caps,mut q)
            seen[idx] = at+1
            pc = b
        } else if k == 23 {
            if a < caps.len() {
                let old = caps[a]
                caps[a] = at
                enqueue(r,t,begin,at,end,b,mut seen,mut caps,mut q)
                caps[a] = old
                return
            }
            pc = b
        } else if k == 24 {
            if !assertion(r,a,t,begin,at,end) { return }
            pc = b
        } else {
            q.push(pc); q.push(at)
            for i in 0..caps.len() { q.push(caps[i]) }
            return
        }
    }
}
fn search(r: Vec[i64], t: Bytes, from: i64, end: i64, capture: bool) -> Vec[i64] {
    var best: Vec[i64] = Vec.new()
    if r[3] != 0 || from < 0 || end > t.len() || from > end { return best }
    if end-from < r[17] { return best }
    if r[6] == 0 {
        var full: Vec[i64] = Vec.with_capacity(r.len())
        for j in 0..r.len() { full.push(r[j]) }
        let entry = emit(mut full,r[8],r[15])
        full[6] = entry
        return search(full,t,from,end,capture)
    }
    var slots = 2
    if capture { slots += 2*r[2] }
    var longest = !capture && r[16] == 0
    if longest && r[18] != 0 {
        for i in 0..end { if t[i] >= 128 { longest = false; break } }
    }
    if r[12]==2 { return backrefs(r,t,from,end) }
    if r[10] != 0 { longest = true }
    if r[13] != 0 {
        let first = prefix(r,t,from,end)
        if first < 0 { return best }
        if r[21] != 0 { best.push(first); best.push(first+r[20]); return best }
        if longest && !capture && end-first >= 24 {
            let stop = dfa(r,t,first,end,false)
            if stop >= 0 { best.push(first); best.push(stop); return best }
        }
    }
    var caps: Vec[i64] = Vec.zeroed(slots)
    var seen: Vec[i64] = Vec.zeroed((r.len()-r[15])/6)
    var q: Vec[i64] = Vec.new()
    var next: Vec[i64] = Vec.new()
    var at = from
    var interiorUntil = 0
    if r[14] == 0 && from > 0 && from < end && (t[from]&192) == 128 {
        var prev = from-1
        while prev > 0 && from-prev < 3 && (t[prev]&192) == 128 { prev -= 1 }
        let high = prev+width(scalar(t,prev,end))
        if high > from { at = high }
    }
    while at <= end {
        if best.len() == 0 {
            if q.len() == 0 && r[13] != 0 {
                at = prefix(r,t,at,end)
                if at < 0 || at >= end { break }
            }
            if r[14] != 0 || at >= interiorUntil {
                if at < end && t[at] >= 194 { interiorUntil = at+width(scalar(t,at,end)) }
                caps[0] = at
                for j in 1..slots { caps[j] = -1 }
                add(r,t,at,end,r[6],mut seen,mut caps,mut q)
            }
        }
        next.clear()
        var j = 0
        while j < q.len() {
            let pc = q[j]
            let due = q[j+1]
            let lo = q[j+2]
            if best.len() > 0 && lo > best[0] { break }
            for k in 0..slots { caps[k] = q[j+2+k] }
            j += slots+2
            if due > at {
                if due == at+1 { add(r,t,due,end,pc,mut seen,mut caps,mut next) }
                else { next.push(pc); next.push(due); for k in 0..slots { next.push(caps[k]) } }
            } else if r[pc] == 25 {
                if best.len()>0 && best[0]==lo && best[1]==at { continue }
                best.clear()
                for k in 0..slots { best.push(caps[k]) }
                best[1] = at
                if !longest { break }
            } else if at < end {
                let n = r[pc+1]
                var x = t[at]
                var step = 1
                if x >= 128 && (r[n+5]&8) != 0 { x = scalar(t,at,end); step = width(x) }
                if !(r[10]==2 && x==0) && holds(r,n,x) {
                    let dest = r[pc+2]
                    if step == 1 { add(r,t,at+1,end,dest,mut seen,mut caps,mut next) }
                    else { next.push(dest); next.push(at+step); for k in 0..slots { next.push(caps[k]) } }
                }
            }
        }
        if next.len() == 0 && best.len() != 0 { break }
        q.clear()
        for k in 0..next.len() { q.push(next[k]) }
        at += 1
    }
    best
}
// A capture-sensitive path cannot be merged by PC alone. Keep split frames
// on a heap stack and bound the work as in bsed's PCRE fallback.
fn backrefs(r:Vec[i64],t:Bytes,from:i64,end:i64)->Vec[i64] {
    var caps:Vec[i64]=Vec.zeroed(2+2*r[2])
    var stack:Vec[i64]=Vec.new()
    let result = referenced(r,t,0,from,end,mut caps,mut stack)
    if result <= 0 { caps.clear(); if result < 0 { caps.push(-1) } }
    caps
}
pub fn referenced(r:Vec[i64],t:Bytes,begin:i64,from:i64,end:i64,mut caps:Vec[i64],mut stack:Vec[i64])->i64 {
    while caps.len() < 2+2*r[2] { caps.push(-1) }
    var sp=0; var steps=0
    for start in from..end+1 {
        caps[0]=start
        for j in 1..caps.len() {caps[j]=-1}
        var pc=r[6];var i=start;var empty=0
        while true {
            steps+=1
            if steps>10000000 {return -1}
            let op=r[pc];let a=r[pc+1];let b=r[pc+2]
            if op==25 {caps[1]=i;return 1}
            if op==21 {
                if i<end && !(r[10]==2 && t[i]==0) && holds(r,a,t[i]) {i+=1;pc=b;empty=0;continue}
            } else if empty<r.len() {
                empty+=1
                if op==22 {
                    if sp==stack.len() {for j in 0..caps.len()+3 {stack.push(0)}}
                    stack[sp]=b;stack[sp+1]=i;stack[sp+2]=empty;sp+=3
                    for j in 0..caps.len() {stack[sp]=caps[j];sp+=1};pc=a;continue
                }
                if op==23 {caps[a]=i;pc=b;continue}
                if r[a+1]<1000 {if assertion(r,a,t,begin,i,end) {pc=b;continue}}
                else {
                    let g=(r[a+1]-1000)*2;let lo=caps[g];let n=caps[g+1]-lo
                    if lo>=0 && n>=0 && i+n<=end {
                        var ok=true
                        for j in 0..n {
                            let x=t[lo+j];let y=t[i+j]
                            if x!=y && ((r[1]&1)==0 || !alpha(x) || (x|32)!=(y|32)) {ok=false;break}
                        }
                        if ok {i+=n;pc=b;if n>0 {empty=0};continue}
                    }
                }
            }
            if sp==0 {break};sp-=caps.len()+3;pc=stack[sp];i=stack[sp+1];empty=stack[sp+2]
            for j in 0..caps.len() {caps[j]=stack[sp+3+j]}
        }
    }
    0
}
pub fn find(r: Vec[i64], t: Bytes, from: i64, end: i64) -> Vec[i64] { search(r,t,from,end,false) }
pub fn captures(r: Vec[i64], t: Bytes, from: i64, end: i64) -> Vec[i64] { search(r,t,from,end,true) }
pub fn find_first(r: Vec[i64], t: Bytes, from: i64, end: i64) -> Vec[i64] {
    let cap = captures(r,t,from,end)
    var span: Vec[i64] = Vec.new()
    if cap.len() > 0 { span.push(cap[0]); span.push(cap[1]) }
    span
}
// The sed whole-buffer literal plan uses this only for a nonempty exact prefix.
pub fn prefix(r: Vec[i64], t: Bytes, from: i64, end: i64) -> i64 {
    var at = from
    let len = r[20]
    while at+len <= end {
        at = t.find_byte(r[13]-1,at)
        if at < 0 || at+len > end { return -1 }
        var pc = r[19]
        var i = 1
        while i < len {
            pc = r[pc+2]
            let n = r[pc+1]
            if t[at+i] != r[n+1] { break }
            i += 1
        }
        if i == len { return at }
        at += 1
    }
    -1
}
// Subset construction for small, assertion-free machines. Bit zero is Match.
// Captures do not affect reachability, so saves are epsilon edges here.
// Compile a tagged byte DFA for concatenations of single atoms and runs.
// State i means i atoms consumed. A loop and the next atom must have
// disjoint classes: then every capture is a pair of state boundaries.
// Reject ambiguous/nullable programs before touching the output.
pub fn run_table(r: Vec[i64], sep: i64, mut edge: Bytes, mut tags: Vec[i64]) -> i64 {
    if r[10] != 1 || r[12] == 2 || r[7] != 0 || r[6] == 0 || r.len()-r[15] > 768 { return 0 }
    var pc = r[6]
    var state = 0
    for x in 0..256 { edge.push(0) }
    while r[pc] != 25 {
        if r[pc] == 23 {
            let tag = r[pc+1]
            if tags[tag] >= 0 { return 0 }
            tags[tag] = state
            pc = r[pc+2]
            continue
        }
        if r[pc] != 21 || state >= 64 { return 0 }
        let atom = r[pc+1]
        if (r[atom+5]&8) != 0 { return 0 }
        var next = r[pc+2]
        var repeat = false
        if r[next] == 22 {
            // Both A+ and AA*; the latter may use equivalent classes.
            let body = r[next+1]
            if r[body] != 21 || r[body+2] != next { return 0 }
            let other = r[body+1]
            if (r[other+5]&8) != 0 { return 0 }
            if other != atom {
                for x in 0..256 { if holds(r,atom,x) != holds(r,other,x) { return 0 } }
            }
            repeat = true
            next = r[next+2]
        }
        for x in 0..256 {
            let i = state*256+x
            if x != sep && holds(r,atom,x) {
                if edge[i] != 0 { return 0 }
                edge[i] = state+1
                if repeat { edge.push(state+1) } else { edge.push(0) }
            } else { edge.push(0) }
        }
        state += 1
        pc = next
    }
    tags[0] = 0; tags[1] = state
    for i in 0..tags.len() { if tags[i] < 0 { return 0 } }
    state
}

// Return the next start; record the end of each atom in bound. When
// atom one loops, all starts in that run share the same possible tails.
pub fn run_span(edge: Bytes, accept: i64, t: Bytes, from: i64, low: i64, high: i64, mut bound: Vec[i64]) -> i64 {
    var at = from
    let n = t.len()
    while at < n {
        if low == high {
            at = t.find_byte(low,at)
            if at < 0 { return -1 }
        } else if low >= 0 {
            while at+32 <= n {
                let v = u8x32.load(t,at)
                let m = v.ge(u8x32.splat(low)).bitmask() & v.le(u8x32.splat(high)).bitmask()
                if m != 0 { at += bits.ctz(m); break }
                at += 32
            }
        }
        while at < n && edge[t[at]] == 0 { at += 1 }
        if at == n { break }
        bound[0] = at
        var state = 1
        var pos = at+1
        while pos < n {
            let dest = edge[state*256+t[pos]]
            if dest == 0 { break }
            if dest != state { bound[state] = pos; state = dest }
            pos += 1
        }
        bound[state] = pos
        if state == accept { return at }
        at = bound[1]
    }
    -1
}

fn pcBit(r: Vec[i64], pc: i64) -> i64 { 1 << ((pc-r[15])/6) }
fn closure(r: Vec[i64], seed: i64) -> i64 {
    var seen = 0
    var live = 0
    var todo = seed
    while todo != 0 {
        var i = 0
        while ((todo>>i)&1) == 0 { i += 1 }
        let bit = 1 << i
        let pc = r[15]+6*i
        seen = seen | bit
        if r[pc] == 22 { todo = todo | pcBit(r,r[pc+1]) | pcBit(r,r[pc+2]) }
        else if r[pc] == 23 { todo = todo | pcBit(r,r[pc+2]) }
        else { live = live | bit }
        todo = todo & (~seen)
    }
    live
}
// Any accepts immediately and injects new starts. Anchored mode remembers the
// last accepting end. A non-ASCII transition or ineligible program returns -2.
fn dfa(r: Vec[i64], t: Bytes, start: i64, end: i64, any: bool) -> i64 {
    if r[7] != 0 || r[6] == 0 || r.len()-r[15] > 360 { return -2 }
    var edges: Vec[i64] = Vec.zeroed(1024)
    transitions(r,t,start,end,any,0,mut edges)
}
fn transitions(r: Vec[i64], t: Bytes, start: i64, end: i64, any: bool, id: i64, mut edges: Vec[i64]) -> i64 {
    let initial = closure(r,pcBit(r,r[6]))
    var state = initial
    var last = -1
    var at = start
    // Direct-mapped lazy transition cache. Verify both keys on collision.
    while state != 0 {
        if (state&1) != 0 {
            last = at
            if any { return last }
        }
        if at >= end { break }
        let c = t[at]
        if c >= 128 && (r[1]&8) != 0 { return -2 }
        let key = ((state ^ (state>>8) ^ (state>>16) ^ (state>>32) ^ c ^ id)&255)*4
        if edges[key] == state && edges[key+1] == c && edges[key+3] == id { state = edges[key+2] }
        else {
            var bits = state>>1
            var pc = r[15]+6
            var target = 0
            while bits != 0 {
                if (bits&1) != 0 && holds(r,r[pc+1],c) { target = target | pcBit(r,r[pc+2]) }
                bits = bits>>1
                pc += 6
            }
            edges[key] = state; edges[key+1] = c
            state = closure(r,target)
            if any { state = state | initial }
            edges[key+2] = state; edges[key+3] = id
        }
        at += 1
    }
    last
}
pub fn address_match(r: Vec[i64], t: Bytes, from: i64, end: i64, id: i64, mut edges: Vec[i64]) -> bool {
    if r[3] != 0 || from < 0 || from > end || end > t.len() || end-from < r[17] { return false }
    var start = from
    if r[13] != 0 {
        start = prefix(r,t,from,end)
        if start < 0 { return false }
        if r[21] != 0 { return true }
    }
    if r[7] == 0 && r[6] != 0 && r.len()-r[15] <= 360 {
        let stop = transitions(r,t,start,end,true,id,mut edges)
        if stop != -2 { return stop >= 0 }
    }
    let hit = find(r,t,start,end)
    hit.len() > 0
}
fn append(mut out: Bytes, t: Bytes, lo: i64, hi: i64) {
    for i in lo..hi { out.push(t[i]) }
}
pub fn expand_template_into(r: Vec[i64], tpl: Bytes, t: Bytes, cap: Vec[i64], mut out: Bytes) {
    var i = 0
    while i < tpl.len() {
        let c = tpl[i]
        i += 1
        if c != 36 { out.push(c); continue }
        if byte(tpl,i) == 36 { out.push(36); i += 1; continue }
        let brace = byte(tpl,i) == 123
        var a = i
        if brace { a += 1 }
        var b = a
        var idx = 0
        while b < tpl.len() {
            let x = tpl[b]
            if !ident(x) && !(brace && (x >= 128 || x == 46 || x == 91 || x == 93)) { break }
            if !digit(x) || idx > 1000000 { idx = -1 }
            else if idx >= 0 { idx = idx*10+x-48 }
            b += 1
        }
        if a == b || (brace && byte(tpl,b) != 125) { out.push(36); continue }
        i = b
        if brace { i += 1 }
        if idx < 0 { idx = nameIndex(r,tpl,a,b) }
        if idx >= 0 && idx*2+1 < cap.len() && cap[idx*2] >= 0 { append(mut out,t,cap[idx*2],cap[idx*2+1]) }
    }
}
fn walk(r: Vec[i64], t: Bytes, from: i64, end: i64, tpl: Bytes, replace: bool, mut out: Bytes, mut spans: Vec[i64]) {
    if from < 0 || end > t.len() || from > end { return }
    var at = from
    var prev = -1
    var copied = from
    while at <= end {
        let cap = search(r,t,at,end,replace)
        if cap.len() == 0 { break }
        let lo = cap[0]
        let hi = cap[1]
        if lo != hi || hi != prev {
            if replace {
                append(mut out,t,copied,lo)
                expand_template_into(r,tpl,t,cap,mut out)
                copied = hi
            } else { spans.push(lo); spans.push(hi) }
            prev = hi
        }
        at = hi
        if hi == lo {
            if r[14] != 0 { at += 1 } else { at += width(scalar(t,hi,end)) }
        }
    }
    if replace { append(mut out,t,copied,end) }
}
pub fn find_all(r: Vec[i64], t: Bytes, from: i64, end: i64) -> Vec[i64] {
    var spans: Vec[i64] = Vec.new()
    var out = Bytes.new()
    let tpl = Bytes.new()
    walk(r,t,from,end,tpl,false,mut out,mut spans)
    spans
}
pub fn replace_all(r: Vec[i64], t: Bytes, from: i64, end: i64, tpl: Bytes) -> Bytes {
    var spans: Vec[i64] = Vec.new()
    var out = Bytes.with_capacity(t.len())
    walk(r,t,from,end,tpl,true,mut out,mut spans)
    out
}
