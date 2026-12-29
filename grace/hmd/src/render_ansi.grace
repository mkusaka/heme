use std.str
use utf
use data
use scan

fn embedded(c: i64) -> bool {
    c == 255 || c == 127 || (c < 32 && c != 27 && c != 24 && c != 26 && c != 10)
}
fn sequence(b: Bytes, i: i64, c: i64) -> i64 {
    var j = i+utf.width(c)
    var op = c-64
    if c == 27 {
        while j < b.len() && embedded(b[j]) { j += 1 }
        if j == b.len() { return j }
        op = b[j]
        if op >= 128 || op == 27 || op == 10 { return j }
        j += 1
    }
    if op == 91 {
        while j < b.len() {
            let x = b[j]
            if (x >= 128 && x != 255) || x == 27 || x == 10 { break }
            j += 1
            if (x >= 64 && x <= 126) || x == 24 || x == 26 { break }
        }
    } else if op == 93 || op == 80 || op == 88 || op == 94 || op == 95 {
        while j < b.len() {
            if (op == 93 && b[j] == 7) || b[j] == 24 || b[j] == 26 { return j+1 }
            if j+1 < b.len() && ((b[j] == 27 && b[j+1] == 92) || (b[j] == 194 && b[j+1] == 156)) { return j+2 }
            if b[j] == 27 || (b[j] == 194 && j+1 < b.len() && b[j+1] >= 128 && b[j+1] < 160) { return j }
            j += 1
        }
    } else if op >= 32 && op < 48 {
        while j < b.len() && ((b[j] >= 32 && b[j] < 48) || embedded(b[j])) { j += 1 }
        if j < b.len() && ((b[j] >= 48 && b[j] < 127) || b[j] == 24 || b[j] == 26) { j += 1 }
    }
    j
}
// Strip terminal sequences before Markdown recognition. Preserve line
// boundaries through control strings and leave ordinary ESC pairs to clean.
pub fn strip_into(s: str) -> str {
    let b = Bytes.from_str(s)
    var out = Bytes.with_capacity(b.len())
    var i = 0
    while i < b.len() {
        let c = utf.decode_utf8_unit(b,i,b.len())
        var j = i+utf.width(c)
        if c == 27 || (c >= 128 && c < 160) {
            j = sequence(b,i,c)
            var p = i+utf.width(c)
            if c == 27 {
                while p < j && embedded(b[p]) {
                    if b[p] < 32 { out.push(b[p]) }
                    p += 1
                }
            }
            let op = if c != 27 { c-64 } else if p < j { b[p] } else { -1 }
            if c == 27 && j == i+2 && op >= 48 && !scan.contains("[]PX^_",op) {
                out.push(27); out.push(op)
            } else {
                let control_string = scan.contains("]PX^_",op)
                let final = b[j-1]
                let interrupted = op >= 32 && op < 48 && (final < 48 || final >= 127)
                var keep = false
                for k in p..j {
                    let x = b[k]
                    if interrupted && (x == 41 || x == 34 || x == 39) { keep = true }
                    if x == 10 || (keep && x >= 32 && x < 48) || (!control_string && embedded(x) && x < 32) { out.push(x) }
                }
            }
        } else { for k in i..j { out.push(b[k]) } }
        i = j
    }
    out.to_str()
}
pub fn clean(s: str) -> str {
    let b = Bytes.from_str(s)
    var out = Bytes.with_capacity(b.len())
    var i = 0
    while i < b.len() {
        let c = utf.decode_utf8_unit(b,i,b.len())
        if c == 27 || (c >= 128 && c < 160) { i = sequence(b,i,c); continue }
        let j = i+utf.width(c)
        if c == 9 || (c >= 32 && c <= 1114111 && c != 127 && c != 1564 && c != 8206 && c != 8207 && !(c >= 8232 && c <= 8238) && !(c >= 8294 && c <= 8297)) {
            for k in i..j { out.push(b[k]) }
        }
        i = j
    }
    out.to_str()
}
// Count only displayed clusters. Fit and word wrap share this iterator.
fn advance(b: Bytes, i: i64, mut cols: i64) -> i64 {
    let c = utf.decode_utf8_unit(b,i,b.len())
    if c == 27 || (c >= 128 && c < 160) { return sequence(b,i,c) }
    var j = i+utf.width(c)
    var w = 1
    // ASCII never hits either Unicode range table. Still inspect the next
    // scalar: variation selectors and joiners can change this cluster.
    if c < 32 { w = 0 } else if c >= 128 {
        if data.zero(c) { w = 0 } else if data.wide(c) { w = 2 }
    }
    while j < b.len() && b[j] >= 128 {
        let d = utf.decode_utf8_unit(b,j,b.len())
        if d == 8205 && j+3 < b.len() {
            j += 3
            let x = utf.decode_utf8_unit(b,j,b.len())
            if data.wide(x) { w = 2 }
            j += utf.width(x)
        } else if data.zero(d) {
            if d == 65039 { w = 2 }
            j += utf.width(d)
        } else if c >= 127462 && c <= 127487 && d >= 127462 && d <= 127487 { w = 2; j += 4; break } else { break }
    }
    cols += w
    j
}
pub fn width(s: str) -> i64 {
    let b = Bytes.from_str(s)
    var i = 0
    var cols = 0
    while i < b.len() { i = advance(b,i,mut cols) }
    cols
}
pub fn fit(s: str, limit: i64) -> str {
    let b = Bytes.from_str(s)
    var i = 0
    var cols = 0
    while i < b.len() {
        let j = advance(b,i,mut cols)
        if cols > limit { return str.slice(s,0,i)+"\x1b[0m" }
        i = j
    }
    s
}
pub fn wrap(s: str, limit: i64) -> str {
    if str.len(s) <= limit { return s }
    var b = Bytes.from_str(s)
    var i = 0
    var col = 0
    var last = 0
    var before = 0
    while i < b.len() {
        if b[i] == 10 { col = 0; before = 0; i += 1; continue }
        if b[i] == 32 { last = i; before = col; col += 1; i += 1; continue }
        let prev = col
        i = advance(b,i,mut col)
        if col > prev && col > limit && before > 0 { b[last] = 10; col -= before+1; before = 0 }
    }
    b.to_str()
}
pub fn nested(w: i64, step: i64) -> i64 {
    if w <= 20 { return w }
    if w-step < 20 { return 20 }
    w-step
}
pub fn merge_bars(s: str) -> str {
    let adjacent = "│ \x1b[22m\x1b[2m│ "
    if !str.contains(s,adjacent) { return s }
    var out = Bytes.new()
    var i = 0
    let n = str.len(s)
    while i < n {
        if str.byte_at(s,i) == 226 && scan.starts(s,i,adjacent) {
            out.push_str("│ ")
            i += str.len(adjacent)-4
        } else { out.push(str.byte_at(s,i)); i += 1 }
    }
    out.to_str()
}
pub fn prefix(text: str, lead: str, cont: str) -> str {
    var out = Bytes.new()
    let lines = str.lines(text)
    var intensity = 0
    for i in 0..lines.len() {
        let line = lines.get(i)
        if line != "" || (i == 0 && lead != cont) {
            if i == 0 { out.push_str(lead) } else { out.push_str(cont) }
            // Inner quote prefixes already restore their own line style.
            if i > 0 && intensity != 0 && !scan.starts(line,scan.run(line,0,32),"\x1b[2m│ ") {
                let indent = scan.run(line,0,32)
                out.push_str(str.slice(line,0,indent))
                if intensity == 1 { out.push_str("\x1b[1m") } else { out.push_str("\x1b[2m") }
                out.push_str(scan.tail(line,indent))
            } else { out.push_str(line) }
            if str.contains(cont,"│") {
                for j in 0..str.len(line) {
                    if str.byte_at(line,j) == 27 {
                        if scan.starts(line,j,"\x1b[1m") { intensity = 1 } else if scan.starts(line,j,"\x1b[2m") { intensity = 2 } else if scan.starts(line,j,"\x1b[22m") || scan.starts(line,j,"\x1b[0m") { intensity = 0 }
                    }
                }
            }
        }
        out.push(10)
    }
    out.to_str()
}
pub fn code(s: str, nested_block: bool) -> str {
    var out = Bytes.new()
    if !nested_block { out.push_str("\x1b[2m") }
    let lines = str.lines(s)
    for i in 0..lines.len() {
        if nested_block { out.push_str("\x1b[2m") }
        out.push_str("  "+clean(lines.get(i)))
        if nested_block { out.push_str("\x1b[22m") }
        out.push(10)
    }
    if !nested_block { out.push_str("\x1b[22m") }
    out.to_str()
}
