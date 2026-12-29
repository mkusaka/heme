use std.str
use std.simd.{u8x32}
use argv
use utf

pub fn bom_start(o: Vec[i64], b: Bytes) -> i64 {
    if o[13] == 0 && b.len() >= 3 && b[0] == 239 && b[1] == 187 && b[2] == 191 { return 3 }
    0
}
fn newline(x: i64) -> bool { x == 10 || x == 13 }
fn skip_cr(b: Bytes, i: i64) -> i64 {
    if b[i] == 13 && i+1 < b.len() && b[i+1] == 10 { return i+2 }
    i+1
}
pub fn append(mut out: Bytes,b: Bytes,a: i64,z: i64) {
    var k = a
    if z-a >= 32 {
        let text = b.slice_str(a,z-a)
        out.push_str(text)
        k += str.len(text)
    }
    while k < z { out.push(b[k]); k += 1 }
}
pub fn escaped(mut out: Bytes,b: Bytes,a: i64,z: i64) {
    for i in a..z {
        let c = b[i]
        if c == 10 { out.push_str("\\n") } else if c == 13 { out.push_str("\\r") } else if c == 9 { out.push_str("\\t") } else if c == 92 { out.push_str("\\\\") } else { out.push(c) }
    }
}
pub fn diag(s: str) -> str {
    let b = Bytes.from_str(s)
    var out = Bytes.new()
    escaped(out,b,0,b.len())
    out.to_str()
}
fn invalid(kind: i64,line: i64,p: i64,selector: str) {
    if selector != "" {
        let s = diag(selector)
        if kind == 0 { argv.fault("unclosed quote in column selector '"+s+"'") }
        if kind == 1 { argv.fault("unescaped quote in column selector '"+s+"' (wrap in '\"' and double inner '\"')") }
        if kind == 2 { argv.fault("text after closing quote in column selector '"+s+"'") }
        argv.fault("column selector '"+s+"' exceeds CSV limits")
    }
    let msg = match kind {
        0 => "unclosed quote", 1 => "quote inside an unquoted field", 2 => "text after a closing quote", 3 => "field over its cap", _ => "too many fields in a row"
    }
    argv.fault(msg+" at line "+str.from_i64(line)+", byte "+str.from_i64(p+1))
}
// Scan long spans in vector-sized runs. The caller handles the final
// partial block and all special bytes, including pairs across a seam.
fn run(b: Bytes,start: i64,d: i64,q: i64) -> i64 {
    var i = start
    while i+32 <= b.len() {
        let x = u8x32.load(b,i)
        if x.eq(u8x32.splat(q)).any() || x.eq(u8x32.splat(d)).any() || x.eq(u8x32.splat(13)).any() || x.eq(u8x32.splat(10)).any() { break }
        i += 32
    }
    i
}
// The row reader checks structural errors before delivering fields. An
// unterminated final quote is instead diagnosed at EOF, after earlier fields.
fn validate_row(b: Bytes,o: Vec[i64],sp: Vec[i64]) {
    if sp.len() == 0 { return }
    if o[19] > 0 { validate_field(b,o[17],o[18],o[19]) }
    for j in 0..sp.len()/4 {
        let k = j*4
        validate_field(b,sp[k],sp[k+1],sp[k+2])
    }
}
// Each span stores decoded [start,end), physical line, and quoted flag.
// Collapse doubled quotes in consumed bytes only, preserving absolute offsets.
pub fn scan_row(mut b: Bytes, mut p: i64, mut line: i64, o: Vec[i64], mut sp: Vec[i64], selector: str) -> bool {
    sp.clear()
    let n = b.len()
    let d = o[0]
    let q = o[1]
    let cap = o[3]
    var i = p
    while i < n && b[i] == o[2] {
        while i < n && !newline(b[i]) { i += 1 }
        if i < n { i = skip_cr(b,i); line += 1 }
    }
    if i == n { p = n; return false }
    if newline(b[i]) { p = skip_cr(b,i); line += 1; return true }
    while true {
        if sp.len() >= 262144 { invalid(4,line,i,selector) }
        let origin = i
        let first = line
        var a = i
        var z = i
        var quoted = 0
        if i < n && b[i] == q {
            i += 1; a = i; quoted = 1
            var pairs = 0
            while i < n {
                if i-a >= 8 && (i-a)%32 == 8 {
                    i = run(b,i,q,q)
                    if i-a > cap { invalid(3,first,origin,selector) }
                    if i == n { break }
                }
                if b[i] == q {
                    if i+1 == n || b[i+1] != q { break }
                    i += 2; pairs += 1
                } else if newline(b[i]) { i = skip_cr(b,i); line += 1 } else { i += 1 }
                if i-a > cap { invalid(3,first,origin,selector) }
            }
            if i == n {
                if o[15] == 1 { validate_row(b,o,sp) }
                invalid(0,first-o[16],origin,selector)
            }
            z = i; i += 1
            if i < n && b[i] != d && !newline(b[i]) {
                if o[11] == 1 { invalid(2,line,i,selector) }
                quoted = 0; a = origin
            } else if pairs > 0 {
                var r = a
                var w = a
                while r < z {
                    let c = b[r]
                    b[w] = c; w += 1; r += 1
                    if c == q { r += 1 }
                }
                z = w
            }
        }
        if quoted == 0 {
            while i < n && b[i] != d && !newline(b[i]) {
                if b[i] == q && o[11] == 1 { invalid(1,line,i,selector) }
                i += 1
                if i-origin == 8 { i = run(b,i,d,q) }
                if i-origin > cap { invalid(3,first,origin,selector) }
            }
            z = i
        }
        sp.push(a); sp.push(z); sp.push(first); sp.push(quoted)
        if i == n || b[i] != d { break }
        i += 1
    }
    if o[15] == 1 { validate_row(b,o,sp) }
    if selector != "" && i < n { argv.fault("unquoted line break in column selector '"+diag(selector)+"' (wrap multiline names in '\"')") }
    if i < n { i = skip_cr(b,i); line += 1 }
    p = i
    true
}
pub fn validate_field(b: Bytes,a: i64,z: i64,first: i64) {
    let at = utf.invalid_at(b,a,z)
    if at >= 0 {
        var line = first
        for i in a..at { if b[i] == 13 || (b[i] == 10 && (i == a || b[i-1] != 13)) { line += 1 } }
        argv.fault("field is not valid UTF-8 at line "+str.from_i64(line)+", field byte "+str.from_i64(at-a+1))
    }
}
pub fn write_row_for(mut out: Bytes,b: Bytes,sp: Vec[i64],cols: Vec[i64],o: Vec[i64],tsv: bool) {
    var d = o[0]
    var q = o[1]
    if tsv { d = 9; q = 34 }
    var count = sp.len()/4
    if cols.len() > 0 { count = cols.len() }
    for j in 0..count {
        if j > 0 { out.push(d) }
        var k = j*4
        if cols.len() > 0 { k = cols[j]*4 }
        var a = 0
        var z = 0
        if k < sp.len() { a = sp[k]; z = sp[k+1] }
        var wrap = (a == z && count == 1) || (j == 0 && a < z && b[a] == o[2])
        for i in a..z { if b[i] == d || b[i] == q || newline(b[i]) { wrap = true; break } }
        if !wrap { append(out,b,a,z); continue }
        out.push(q)
        var from = a
        for i in a..z { if b[i] == q { append(out,b,from,i+1); out.push(q); from = i+1 } }
        append(out,b,from,z); out.push(q)
    }
    out.push(10)
}
