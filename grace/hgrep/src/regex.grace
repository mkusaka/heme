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
pub fn width(x: i64) -> i64 {
    if x < 128 { return 1 }
    if x < 2048 { return 2 }
    if x < 65536 { return 3 }
    4
}
pub fn scalar(t: Bytes, i: i64, end: i64) -> i64 {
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
        43 => "lookbehind must have a bounded width of at most 256 scalars",
        44 => "backreference to non-existent capture group",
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
    if r[12]!=0 && !inside {
        if b==75 || b==71 || b==88 || b==82 { return node(mut r,17,b,0,0,0) }
        if b==90 { return node(mut r,10,122,0,0,0) }
        if b==104 || b==72 { let h = node(mut r,7,11,8,0,0); return invert(mut r,h,b==72) }
        if b==81 {
            var seq = 0
            while r[0]<p.len() {
                if byte(p,r[0])==92 && byte(p,r[0]+1)==69 { r[0] += 2; break }
                let ch = scalar(p,r[0],p.len()); r[0] += width(ch)
                let lit = rangeNode(mut r,ch,ch)
                if seq==0 { seq = lit } else { seq = node(mut r,11,seq,lit,0,0) }
            }
            return seq
        }
        if (digit(b) && b!=48) || b==107 || b==103 {
            var id = -1
            if digit(b) { r[0] -= 1; id = number(mut r,p) }
            else {
                let left = byte(p,r[0]); var right = 62
                if left==123 { right = 125 } else if left==39 { right = 39 }
                let lo = r[0]+1; let hi = p.find_byte(right,lo)
                if hi<lo { return fail(mut r,44,start,r[0]) }
                id = str.parse_i64_or(p.slice_str(lo,hi-lo),-1)
                if id<0 { id = nameIndex(r,p,lo,hi) }
                r[0] = hi+1
            }
            if id<=0 || id>r[2] { return fail(mut r,44,start,r[0]) }
            return node(mut r,16,id,0,0,0)
        }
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
                var ucp = r[12]
                if (r[1]&64)!=0 { ucp = 1 }
                let a = node(mut r,7,k,ucp*(r[1]&8),0,0)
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
fn maxWidth(r: Vec[i64],n: i64) -> i64 {
    if n==0 { return 0 }
    let op = r[n]
    if op<10 { return 1 }
    if op==10 || op==15 { return 0 }
    if op>=16 { return 257 }
    let a = maxWidth(r,r[n+1])
    if a>256 { return 257 }
    if op==14 { return a }
    if op==13 { if r[n+3]<0 { return 257 }; return a*r[n+3] }
    let b = maxWidth(r,r[n+2])
    if op==11 { return a+b }
    if a>b { return a }; b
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
        if r[12]!=0 {
            if c==35 {
                let stop = p.find_byte(41,r[0]); if stop<0 { return fail(mut r,4,start,p.len()) }
                r[0] = stop+1; return 0
            }
            var kind = 0
            if c==61 { kind = 1 } else if c==33 { kind = 2 } else if c==62 { kind = 5 }
            else if c==60 && byte(p,r[0]+1)==61 { kind = 3; r[0] += 1 }
            else if c==60 && byte(p,r[0]+1)==33 { kind = 4; r[0] += 1 }
            if kind>0 {
                r[0] += 1
                let body = expr(mut r,p,depth+1)
                if !eat(mut r,p,41) { return fail(mut r,4,start,r[0]) }
                r[1] = outer
                var bound = 0
                if kind==3 || kind==4 {
                    bound = maxWidth(r,body)
                    if bound>256 { return fail(mut r,43,start,p.len()) }
                }
                return node(mut r,15,body,kind,bound,0)
            }
        }
        if c == 61 { return fail(mut r,7,start,r[0]+1) }
        if c == 33 { ahead = true; r[0] += 1 }
        else if c == 60 || c == 80 {
            if c == 80 { r[0] += 1; if byte(p,r[0]) != 60 { return fail(mut r,22,start,r[0]+1) } }
            r[0] += 1
            if byte(p,r[0]) == 61 || byte(p,r[0]) == 33 { return fail(mut r,12,start,r[0]+1) }
            captureName(mut r,p,start)
            capture = true
        } else if c == 58 || (c==124 && r[12]!=0) { r[0] += 1 }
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
        if r[12]!=0 && eat(mut r,p,43) { a = node(mut r,15,a,5,0,0) }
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
    if k==15 {
        let body = emit(mut r,a,r[15])
        return node(mut r,26,body,next,b,r[n+3])
    }
    if k==16 { return node(mut r,27,a,next,0,0) }
    if k==17 { return node(mut r,28,a,next,0,0) }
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
    if k == 10 || k>=16 { if cost { return 1 }; return 0 }
    if k==15 { if !cost { return 0 }; return 1+measure(r,r[n+1],true) }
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
    var r: Vec[i64] = Vec.zeroed(24)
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
// Like Parsed.allows_line_mode: no text/line anchors or terminator transitions.
pub fn line_safe(r: Vec[i64],crlf: bool) -> bool {
    if r[12]!=0 || r[6]==0 { return false }
    var pc = r[15]
    while pc<r.len() {
        let n = r[pc+1]
        if r[pc]==21 && (holds(r,n,10) || (crlf && holds(r,n,13))) { return false }
        if r[pc]==24 {
            let k = r[n+1]
            if k==65 || k==122 || k==94 || k==36 { return false }
        }
        if r[pc]>25 { return false }
        pc += 6
    }
    true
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
    if k < 10 || k>=15 { return 0 }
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
pub fn guard(r: Vec[i64], n: i64, t: Bytes, at: i64, end: i64) -> bool {
    let k = r[n+1]
    let f = r[n+5]
    let prev = byte(t,at-1)
    var after = -1
    if at < end { after = t[at] }
    if k == 65 { return at == 0 }
    if k == 122 { return at == end }
    if k == 94 { return at == 0 || ((f&2) != 0 && (prev == 10 || ((f&64) != 0 && prev == 13 && after != 10))) }
    if k == 36 { return at == end || ((f&2) != 0 && (after == 10 || ((f&64) != 0 && after == 13)) && !((f&64) != 0 && prev == 13 && after == 10)) }
    var before = prev
    if (f&8) != 0 {
        var j = at-1
        while j > 0 && at-j < 4 && (t[j]&192) == 128 { j -= 1 }
        before = scalar(t,j,at)
        if (k == 1 || r[12]!=0) && j+width(before) != at { before = -1 }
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
        _ => a == b && (before >= 0 || at == 0) && (after >= 0 || at == end)
    }
}
// Per-position epsilon closure. Restore saves when exploring a lower priority arm.
fn add(r: Vec[i64], t: Bytes, at: i64, end: i64, start: i64, mut seen: Vec[i64], mut caps: Vec[i64], mut q: Vec[i64]) {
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
            add(r,t,at,end,a,mut seen,mut caps,mut q)
            seen[idx] = at+1
            pc = b
        } else if k == 23 {
            if a < caps.len() {
                let old = caps[a]
                caps[a] = at
                add(r,t,at,end,b,mut seen,mut caps,mut q)
                caps[a] = old
                return
            }
            pc = b
        } else if k == 24 {
            if !guard(r,a,t,at,end) { return }
            pc = b
        } else {
            q.push(pc); q.push(at)
            for i in 0..caps.len() { q.push(caps[i]) }
            return
        }
    }
}
// The PCRE VM shares predicates, groups and split order with the Pike VM.
// Each choice saves captures and subject position; assertions and atomic
// groups own a separate trail so an outer failure cannot re-enter them.
static mut exhausted: i64 = 0
pub fn take_limit_error() -> bool {
    let old = exhausted; exhausted = 0; old!=0
}
fn same_text(t: Bytes,lo: i64,hi: i64,at: i64,end: i64,fold: bool) -> bool {
    if lo<0 || hi<lo || at+hi-lo>end { return false }
    if !fold { return t.slice_eq(lo,hi-lo,t,at) }
    var p = lo; var q = at
    while p<hi {
        let a = scalar(t,p,hi); let b = scalar(t,q,end)
        if a!=b && (a<0 || b<0 || ucd.fold(a)!=ucd.fold(b)) { return false }
        p += width(a); q += width(b)
    }
    q==at+hi-lo
}
fn attempt(r: Vec[i64],t: Bytes,from: i64,end: i64,start: i64,entry: i64,target: i64,mut caps: Vec[i64],mut budget: Vec[i64]) -> i64 {
    var stack: Vec[i64] = Vec.new()
    var pc = entry; var at = start; var idle = 0
    while true {
        budget[0] += 1
        if budget[0]>33554432 || budget[1]>10000000 || stack.len()>4194304 { exhausted = 1; return -1 }
        let op = r[pc]; let a = r[pc+1]; let b = r[pc+2]
        var ok = true
        let prev = at
        if op==25 {
            if target<0 || at==target { return at }
            ok = false
        } else if op==21 {
            if at>=end { ok = false }
            else {
                var x = t[at]; var step = 1
                if x>=128 && (r[a+5]&8)!=0 { x = scalar(t,at,end); step = width(x) }
                ok = holds(r,a,x); at += step
            }
        } else if op==22 {
            budget[1] += 1
            if idle>r.len() && r[pc+3]!=0 { pc = r[pc+3]; idle = 0; continue }
            for j in 0..caps.len() { stack.push(caps[j]) }
            stack.push(at); stack.push(b); stack.push(idle)
            pc = a; idle += 1; continue
        } else if op==23 { caps[a] = at }
        else if op==24 { ok = guard(r,a,t,at,end) }
        else if op==26 {
            let kind = r[pc+3]; let behind = kind==3 || kind==4
            var sub: Vec[i64] = Vec.zeroed(caps.len())
            var lo = at; var stop = -1
            if behind {
                stop = at
                for j in 0..r[pc+4] {
                    if lo==0 { break }; lo -= 1
                    while lo>0 && (t[lo]&192)==128 { lo -= 1 }
                }
            }
            var result = -1
            while lo<=at {
                for j in 0..caps.len() { sub[j] = caps[j] }
                result = attempt(r,t,from,end,lo,a,stop,sub,budget)
                if exhausted!=0 { return -1 }
                if result>=0 { break }
                lo += width(scalar(t,lo,end))
            }
            if kind==2 || kind==4 { ok = result<0 }
            else {
                ok = result>=0
                if ok {
                    for j in 0..caps.len() { caps[j] = sub[j] }
                    if kind==5 { at = result }
                }
            }
        } else if op==27 {
            let lo = caps[a*2]; let hi = caps[a*2+1]
            ok = same_text(t,lo,hi,at,end,(r[pc+5]&1)!=0)
            if ok { at += hi-lo }
        } else if op==28 {
            if a==75 { caps[0] = at }
            else if a==71 { ok = at==from }
            else {
                let x = scalar(t,at,end)
                if a==82 {
                    ok = (x>=10 && x<=13) || x==133 || x==8232 || x==8233
                    at += width(x); if x==13 && at<end && t[at]==10 { at += 1 }
                } else {
                    ok = x>=0; at += width(x)
                    while at<end {
                        let y = scalar(t,at,end)
                        if y<128 || !ucd.has(224,y) { break }
                        at += width(y)
                    }
                }
            }
        } else { ok = false }
        if ok {
            pc = b
            if prev==at { idle += 1 } else { idle = 0 }
            continue
        }
        if stack.len()==0 { return -1 }
        idle = stack.pop(); pc = stack.pop(); at = stack.pop()
        var j = caps.len(); while j>0 { j -= 1; caps[j] = stack.pop() }
    }
    -1
}
fn backtrack(r: Vec[i64],t: Bytes,from: i64,end: i64) -> Vec[i64] {
    var caps: Vec[i64] = Vec.zeroed(2+2*r[2]); var budget: Vec[i64] = Vec.zeroed(2)
    var at = from
    while at<=end && exhausted==0 {
        if r[13]!=0 { at = prefix(r,t,at,end); if at<0 { break } }
        for j in 0..caps.len() { caps[j] = -1 }
        caps[0] = at; budget[0] = 0; budget[1] = 0
        let hi = attempt(r,t,from,end,at,r[6],-1,caps,budget)
        if hi>=0 { caps[1] = hi; return caps }
        if r[14]!=0 { at += 1 } else { at += width(scalar(t,at,end)) }
    }
    caps.clear(); caps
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
    if r[12]!=0 { return backtrack(r,t,from,end) }
    var slots = 2
    if capture { slots += 2*r[2] }
    var longest = !capture && r[16] == 0
    if longest && r[18] != 0 {
        for i in 0..end { if t[i] >= 128 { longest = false; break } }
    }
    if r[10] != 0 && slots == 2 { longest = true }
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
    var arenaEnd = r.len(); if r[23]>0 { arenaEnd = r[23] }
    var seen: Vec[i64] = Vec.zeroed((arenaEnd-r[15])/6)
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
                best.clear()
                for k in 0..slots { best.push(caps[k]) }
                best[1] = at
                if !longest { break }
            } else if at < end {
                let n = r[pc+1]
                var x = t[at]
                var step = 1
                if x >= 128 && (r[n+5]&8) != 0 { x = scalar(t,at,end); step = width(x) }
                if holds(r,n,x) {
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
// An empty alternative can open the next multiline row even if a greedy
// consuming alternative wins the ordinary search at this same position.
pub fn matches_empty_at(r: Vec[i64],t: Bytes,at: i64,end: i64) -> bool {
    if r[12]!=0 || r[6]==0 {
        let cap = search(r,t,at,end,false)
        return cap.len()>0 && cap[0]==at && cap[1]==at
    }
    var seen: Vec[i64] = Vec.zeroed((r.len()-r[15])/6)
    var caps: Vec[i64] = Vec.new(); var q: Vec[i64] = Vec.new()
    add(r,t,at,end,r[6],seen,caps,q)
    var j = 0
    while j<q.len() { if r[q[j]]==25 { return true }; j += 2 }
    false
}
pub fn find(r: Vec[i64], t: Bytes, from: i64, end: i64) -> Vec[i64] { search(r,t,from,end,false) }
pub fn captures(r: Vec[i64], t: Bytes, from: i64, end: i64) -> Vec[i64] { search(r,t,from,end,true) }
pub fn find_first(r: Vec[i64], t: Bytes, from: i64, end: i64) -> Vec[i64] {
    let cap = captures(r,t,from,end)
    var span: Vec[i64] = Vec.new()
    if cap.len() > 0 { span.push(cap[0]); span.push(cap[1]) }
    span
}
fn prefix(r: Vec[i64], t: Bytes, from: i64, end: i64) -> i64 {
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
// Compile a reusable flat DFA for nonnullable, noncompeting line patterns.
// Take edges are partitioned by their 256-bit alphabet's matching PC masks.
// U+0100 represents word scalars outside Latin-1; other high scalars are dead.
fn finite_class(r: Vec[i64],n: i64) -> bool {
    if r[n]==3 { return finite_class(r,r[n+1]) && finite_class(r,r[n+2]) }
    if r[n]==7 { return r[n+1]==3 }
    if r[n]!=1 || r[n+2]>255 { return false }
    if (r[n+5]&1)==0 { return true }
    if r[n+1]!=r[n+2] { return false }
    // Simple folds with equivalents outside this alphabet stay on the VM.
    let x = ucd.fold(r[n+1])
    x!=107 && x!=115 && x!=229 && x!=255 && x!=223 && x<256
}
fn index_of(v: Vec[i64],x: i64) -> i64 {
    for j in 0..v.len() { if v[j]==x { return j } }
    -1
}
fn predecessors(r: Vec[i64],target: i64) -> i64 {
    var mask = 0; var pc = r[15]+6
    while pc<r.len() {
        if r[pc]==21 && (closure(r,pcBit(r,r[pc+2]))&target)!=0 { mask = mask | pcBit(r,pc) }
        pc += 6
    }
    mask
}
pub fn prepare(mut r: Vec[i64],existence: bool) {
    if r[21]!=0 || r[12]!=0 || r[17]==0 || r[6]==0 || r.len()-r[15]>360 { return }
    var start = r[6]; var left = 0; var right = 0
    if r[11]!=0 { left = r[start+1]; start = r[start+2] }
    var accept = 1; var pc = r[15]+6
    while pc<r.len() {
        let n = r[pc+1]
        if r[pc]==24 {
            if n!=left {
                if right!=0 || r[pc+2]!=r[15] || (r[n+1]!=2 && r[n+1]!=98) { return }
                right = n; accept = pcBit(r,pc)
            }
        } else if r[pc]==21 {
            if (r[n+5]&8)==0 || !finite_class(r,n) { return }
        } else if r[pc]!=22 && r[pc]!=23 { return }
        pc += 6
    }
    var masks: Vec[i64] = Vec.new(); masks.push(0)
    var ids: Vec[i64] = Vec.zeroed(257)
    var initial = closure(r,pcBit(r,start))
    // For line existence with a trailing boundary, search backwards from
    // the suffix. There is no submatch priority to resolve in this mode.
    let reverse = existence && right!=0 && left==0
    if reverse {
        let tail = predecessors(r,accept); accept = initial; initial = tail
    }
    var probes: Vec[i64] = Vec.new()
    for c in 0..257 {
        if c==10 { continue }
        var mask = 0; pc = r[15]+6
        while pc<r.len() {
            if r[pc]==21 && holds(r,r[pc+1],c) { mask = mask | pcBit(r,pc) }
            pc += 6
        }
        var id = index_of(masks,mask)
        if id<0 { id = masks.len(); masks.push(mask) }
        ids[c] = id
        if (mask&initial)!=0 { probes.push(c) }
    }
    // Broad unanchored starts with loops can repeatedly rescan a long
    // failed prefix. Let the ordered subset engine merge those starts.
    if !reverse && left==0 && probes.len()>4 {
        pc = r[15]+6
        while pc<r.len() {
            if r[pc]==22 && r[pc+3]!=0 { return }
            pc += 6
        }
    }
    if probes.len()==0 || (reverse && (probes.len()!=1 || probes[0]>=128)) { return }
    var states: Vec[i64] = Vec.new(); states.push(initial)
    var table: Vec[i64] = Vec.new(); var row = 0
    while row<states.len() {
        if states.len()>128 { return }
        for id in 0..masks.len() {
            var active = states[row]&masks[id]; var target = 0
            var edge = -1; var dest = 0
            if reverse {
                if (active&accept)!=0 { edge = -2 }
                else if active!=0 { dest = predecessors(r,active) }
            } else {
                while active!=0 {
                    let at = r[15]+bits.ctz(active)*6
                    target = target | pcBit(r,r[at+2]); active = active&(active-1)
                }
                dest = closure(r,target)
                if (dest&accept)!=0 {
                    if dest!=accept && (!existence || right!=0) { return }
                    edge = -2; dest = 0
                }
                if (dest&1)!=0 { return }
            }
            if dest!=0 {
                var idx = index_of(states,dest)
                if idx<0 { idx = states.len(); states.push(dest) }
                edge = idx*masks.len()
            }
            table.push(edge)
        }
        row += 1
    }
    let base = r.len(); r[23] = base
    r.push(left); r.push(right); r.push(masks.len())
    var count = probes.len(); if probes[count-1]>=128 || count>4 { count = 0 }
    if reverse { count = -1 }
    // An adjacent compulsory byte gives a pair prefilter. Derive it from
    // transition rows, not pattern spelling; folding is already in ids.
    var second = -1; var other = -1
    if (count == -1 || count==2) && r[17]>=2 {
        let dest = table[ids[probes[0]]]
        if dest>=0 && (count!=2 || table[ids[probes[1]]]==dest) {
            for c in 0..257 {
                if table[dest+ids[c]] == -1 { continue }
                if c>=128 || other>=0 { second = -1; break }
                if second<0 { second = c } else { other = c }
            }
        }
    }
    if probes.len()==1 && probes[0]>=128 && probes[0]<256 {
        // A two-byte Latin-1 scalar: memchr its lead, verify via the class row.
        r.push(1); r.push(192+(probes[0]>>6)); r.push(0); r.push(0); r.push(0)
    } else if second>=0 {
        if other<0 { other = second }
        if reverse { count = -2 } else { count = 5 }
        r.push(count); r.push(probes[0]); r.push(probes[probes.len()-1]); r.push(second); r.push(other)
    } else {
        r.push(count)
        for j in 0..4 { if j<count { r.push(probes[j]) } else { r.push(probes[0]) } }
    }
    for j in 0..ids.len() { r.push(ids[j]) }
    for j in 0..table.len() { r.push(table[j]) }
}
// Edge -1 dies; -2 accepts. Other edges are already scaled row offsets.
// A failed candidate never advances past an overlapping start.
pub fn next_span(r: Vec[i64],d: Bytes,from: i64,mut stop: i64) -> i64 {
    let base = r[23]; let map = base+8; let tab = map+257
    let left = r[base]; let right = r[base+1]; let count = r[base+3]
    var i = from; let end = d.len(); let last = end-r[17]
    if count<0 {
        i += r[17]-1
        while i<end {
            if count == -2 {
                while i+32<=end {
                    let v = u8x32.load(d,i-1)
                    let mask = u8x32.load(d,i).eq(u8x32.splat(r[base+4])).bitmask() & (v.eq(u8x32.splat(r[base+6])).bitmask() | v.eq(u8x32.splat(r[base+7])).bitmask())
                    if mask!=0 { i += bits.ctz(mask); break }; i += 32
                }
            }
            i = d.find_byte(r[base+4],i); if i<0 { break }
            i += 1
            var at = i; var state = 0
            while at>from && state>=0 {
                at -= 1; var x = d[at]
                if x>=128 {
                    let hi = at+1
                    while at>from && hi-at<4 && (d[at]&192)==128 { at -= 1 }
                    x = scalar(d,at,hi); if x<0 || at+width(x)!=hi { break }
                    if x>255 { if !word(x,8) { break }; x = 256 }
                }
                state = r[tab+state+r[map+x]]
            }
            if state == -2 && guard(r,right,d,i,end) { stop = i; return at }
        }
        return -1
    }
    while i<=last {
        if count==1 {
            i = d.find_byte(r[base+4],i); if i<0 || i>last { return -1 }
        } else if count>1 {
            while i+32<=end {
                let v = u8x32.load(d,i)
                var mask = v.eq(u8x32.splat(r[base+4])).bitmask() | v.eq(u8x32.splat(r[base+5])).bitmask()
                if count==5 {
                    if i+32==end { break }
                    let w = u8x32.load(d,i+1)
                    mask = mask & (w.eq(u8x32.splat(r[base+6])).bitmask() | w.eq(u8x32.splat(r[base+7])).bitmask())
                } else if count>2 { mask = mask | v.eq(u8x32.splat(r[base+6])).bitmask() | v.eq(u8x32.splat(r[base+7])).bitmask() }
                if mask!=0 { i += bits.ctz(mask); break }
                i += 32
            }
            if i>last { break }
        }
        if left!=0 && i>0 && d[i-1]<128 && ident(d[i-1]) { i += 1; continue }
        var at = i; var state = 0
        while state>=0 && at<end {
            var x = d[at]; at += 1
            if x>=128 {
                if x<194 { break }
                x = scalar(d,at-1,end); if x<0 { break }
                at += width(x)-1
                if x>255 { if r[map+256]==0 || !word(x,8) { break }; x = 256 }
            }
            state = r[tab+state+r[map+x]]
            if at==i+1 && state != -1 && left!=0 && i>0 && d[i-1]>=128 && !guard(r,left,d,i,end) { state = -1 }
        }
        if state == -2 && (left==0 || d[i]<128 || guard(r,left,d,i,end)) && (right==0 || guard(r,right,d,at,end)) {
            stop = at; return i
        }
        i += 1
    }
    -1
}
// Any accepts immediately and injects new starts. Anchored mode remembers the
// last accepting end. A non-ASCII transition or ineligible program returns -2.
fn dfa(r: Vec[i64], t: Bytes, start: i64, end: i64, any: bool) -> i64 {
    if r[7] != 0 || r[6] == 0 || r.len()-r[15] > 360 { return -2 }
    let initial = closure(r,pcBit(r,r[6]))
    var state = initial
    var last = -1
    var at = start
    // Direct-mapped lazy transition cache. Verify both keys on collision.
    var edges: Vec[i64] = Vec.zeroed(768)
    while state != 0 {
        if (state&1) != 0 {
            last = at
            if any { return last }
        }
        if at >= end { break }
        let c = t[at]
        if c >= 128 { return -2 }
        let key = ((state ^ (state>>8) ^ (state>>16) ^ (state>>32) ^ c)&255)*3
        if edges[key] == state && edges[key+1] == c { state = edges[key+2] }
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
            edges[key+2] = state
        }
        at += 1
    }
    last
}
pub fn is_match(r: Vec[i64], t: Bytes, from: i64, end: i64) -> bool {
    if r[3] != 0 || from < 0 || from > end || end > t.len() || end-from < r[17] { return false }
    var start = from
    if r[13] != 0 {
        start = prefix(r,t,from,end)
        if start < 0 { return false }
        if r[21] != 0 { return true }
    }
    if end-start >= 12 {
        let stop = dfa(r,t,start,end,true)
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
    // Blood's DFA resumes a nullable word run one byte past the
    // zero-width hit. A continuation byte makes the next left half
    // boundary invalid. Ordered alternations use scalar Pike stepping.
    var byteResume = false
    if r[11]!=0 && r[12]==0 && r[14]==0 {
        let body = r[r[r[8]+1]+2]
        if body!=0 && r[body]==13 && r[body+4]==0 && r[r[body+1]]<10 { byteResume = true }
    }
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
            if r[14] != 0 { at += 1 } else {
                let step = width(scalar(t,hi,end)); at += step
                if byteResume && step>1 { at += 1 }
            }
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
