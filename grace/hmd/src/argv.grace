use std.str
use utf
fn hex(x: i64) -> str {
    let digits = "0123456789abcdef"
    let h = x/16
    let l = x%16
    str.slice(digits,h,h+1)+str.slice(digits,l,l+1)
}
pub fn display_safe(path: str) -> str {
    let b = Bytes.from_str(path)
    var out = StringBuilder.new()
    var p = 0
    while p < b.len() {
        let c = utf.decode_utf8_unit(b,p,b.len())
        if c > 1114111 { out.push_str("\\x"+hex(b[p])) } else {
            for k in 0..utf.width(c) { out.push_byte(b[p+k]) }
        }
        p += utf.width(c)
    }
    out.finish()
}
fn invalid_at(b: Bytes) -> i64 {
    var p = 0
    while p < b.len() {
        let c = utf.decode_utf8_unit(b,p,b.len())
        if c > 1114111 {
            let x = b[p]
            if x < 194 || x > 244 { return p }
            var j = p+1
            if j < b.len() {
                let y = b[j]
                if (x == 224 && y < 160) || (x == 237 && y >= 160) || (x == 240 && y < 144) || (x == 244 && y >= 144) { return j }
            }
            while j < b.len() && b[j] >= 128 && b[j] < 192 { j += 1 }
            return j
        }
        p += utf.width(c)
    }
    -1
}
pub fn valid(words: StrVec, i: i64) -> bool {
    let b = Bytes.from_str(words.get(i))
    let k = invalid_at(b)
    if k < 0 { return true }
    var x = 0
    if k < b.len() { x = b[k] }
    eprintln("error: argument "+str.from_i64(i)+" is not valid UTF-8 (byte "+str.from_i64(k)+": 0x"+hex(x)+")\n\nUsage: hmd [OPTIONS] [FILE]\n\nFor more information, try '--help'.")
    false
}
