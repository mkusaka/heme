use std.str
use utf
use md
use render_ansi

// Return the accepted byte count. Only a valid proper prefix of a UTF-8
// scalar can be carried to the next chunk; malformed tails are not deferred.
pub fn chunk_end(b: Bytes, end: i64, eof: bool) -> i64 {
    if eof || end == 0 { return end }
    var i = end-1
    while i > 0 && end-i < 4 && b[i] >= 128 && b[i] < 192 { i -= 1 }
    let c = b[i]
    if c < 194 || c > 244 { return end }
    let need = if c < 224 { 2 } else if c < 240 { 3 } else { 4 }
    if i+need <= end { return end }
    for j in i+1..end {
        let d = b[j]
        if d < 128 || d >= 192 { return end }
        if j == i+1 && ((c == 224 && d < 160) || (c == 237 && d >= 160) || (c == 240 && d < 144) || (c == 244 && d >= 144)) { return end }
    }
    i
}
fn normalize(b: Bytes, end: i64) -> str {
    var start = 0
    if end >= 3 && b[0] == 239 && b[1] == 187 && b[2] == 191 { start = 3 }
    if b.find_byte(0,start) < 0 && b.find_byte(13,start) < 0 { return b.slice_str(start,end-start) }
    var text = Bytes.with_capacity(end)
    var i = start
    while i < end {
        let c = b[i]
        // FF cannot occur in validated UTF-8; use it to carry NUL through
        // Grace's NUL-terminated strings until the appropriate output escaping.
        if c == 0 { text.push(255) } else if c == 13 {
            text.push(10)
            if i+1 < end && b[i+1] == 10 { i += 1 }
        } else { text.push(c) }
        i += 1
    }
    text.to_str()
}
// With whole-file storage we can validate in place. Keep the same validation
// frontier as the chunk reader for output preceding a malformed final read.
pub fn render(b: Bytes, flavor: i64, web: bool, trust: bool, width: i64, mut valid: bool) -> Bytes {
    var i = 0
    var accepted = 0
    valid = true
    while i < b.len() {
        if b[i] < 128 { i += 1; continue }
        let c = utf.decode_utf8_unit(b,i,b.len())
        if c > 1114111 {
            valid = false
            if chunk_end(b,b.len(),false) == i { accepted = i } else { accepted = chunk_end(b,i/65536*65536,false) }
            break
        }
        i += utf.width(c)
    }
    if valid { accepted = b.len() }
    // Valid LF-only HTML needs neither normalization nor a document copy.
    if valid && web && !(b.len() >= 3 && b[0] == 239 && b[1] == 187 && b[2] == 191) && b.find_byte(0,0) < 0 && b.find_byte(13,0) < 0 {
        return md.render_bytes(b,flavor,web,trust,width)
    }
    let text = normalize(b,accepted)
    let doc = if web { text } else { render_ansi.strip_into(text) }
    if !valid { return md.renderer(md.committed(doc),flavor,web,trust,width) }
    md.renderer(doc,flavor,web,trust,width)
}
