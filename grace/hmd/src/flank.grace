use std.str
use scan
use utf
use data
// Whitespace, punctuation/symbol, or word.
fn class(b: Bytes, p: i64) -> i64 {
    if p < 0 || p >= b.len() { return 0 }
    var i = p
    while i > 0 && b[i] >= 128 && b[i] < 192 { i -= 1 }
    let c = utf.decode_utf8_unit(b,i,b.len())
    if scan.ws(c) || c == 11 || c == 160 || c == 5760 || (c >= 8192 && c <= 8202) || c == 8239 || c == 8287 || c == 12288 { return 0 }
    if scan.punct(c) || (c >= 128 && data.punct(c)) { return 1 }
    2
}
// Store open and close events in the consumed delimiter bytes. A tag's
// first byte is signed by direction; its second byte (if any) is skipped.
pub fn delimiters(s: str, f: i64, mut tags: Vec[i64], mut ends: Vec[i64]) {
    let b = Bytes.from_str(s)
    let n = b.len()
    var stack: Vec[i64] = Vec.new()
    var top = 0
    var i = 0
    while i < n {
        if ends[i] > i { i = ends[i]; continue }
        let c = b[i]
        if c != 42 && c != 95 && (c != 126 || f == 1) { i += 1; continue }
        let size = scan.run(s,i,c)
        let start = i
        i += size
        if c == 126 && ((f == 0 && size == 1) || (f == 2 && size > 2)) { continue }
        let left = class(b,start-1)
        let right = class(b,i)
        let lf = right != 0 && (right != 1 || left != 2)
        let rf = left != 0 && (left != 1 || right != 2)
        let open = lf && (c != 95 || !rf || left == 1)
        let close = rf && (c != 95 || !lf || right == 1)
        var remain = size
        let min = if c == 126 && f == 0 { 2 } else { 1 }
        while close && remain >= min && top > 0 {
            var k = top
            var found = false
            while k > 0 && !found {
                k -= 4
                let orig = stack[k+2]
                let pos = stack[k]
                if b[pos] != c { continue }
                if c == 126 {
                    if f == 2 && orig != size { continue }
                } else if (open || stack[k+3] == 1) && (size+orig)%3 == 0 && (size%3 != 0 || orig%3 != 0) { continue }
                found = true
            }
            if !found { break }
            let used = if remain >= 2 && stack[k+1] >= 2 { 2 } else { 1 }
            let kind = if c == 126 { 3 } else { used }
            let a = stack[k]+stack[k+1]-used
            let z = i-remain
            tags[a] = kind
            tags[z] = -kind
            ends[a] = a+used
            ends[z] = z+used
            remain -= used
            stack[k+1] = stack[k+1]-used
            top = k
            if stack[k+1] >= min { top += 4 }
        }
        if open && remain >= min {
            if top == stack.len() { stack.push(0); stack.push(0); stack.push(0); stack.push(0) }
            stack[top] = i-remain
            stack[top+1] = remain
            stack[top+2] = size
            stack[top+3] = if close { 1 } else { 0 }
            top += 4
        }
    }
}
