use std.str
use fuzzy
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
        let c = fuzzy.decode_utf8_unit(b,p,b.len())
        if c > 1114111 { out.push_str("\\x"+hex(b[p])) } else {
            for k in 0..fuzzy.width(c) { out.push_byte(b[p+k]) }
        }
        p += fuzzy.width(c)
    }
    out.finish()
}
fn invalid_at(b: Bytes) -> i64 {
    var p = 0
    while p < b.len() {
        let c = fuzzy.decode_utf8_unit(b,p,b.len())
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
        p += fuzzy.width(c)
    }
    -1
}
fn valid(words: StrVec, i: i64) -> bool {
    let b = Bytes.from_str(words.get(i))
    let k = invalid_at(b)
    if k < 0 { return true }
    var x = 0
    if k < b.len() { x = b[k] }
    eprintln("hfzf: argument "+str.from_i64(i)+" is not valid UTF-8 (byte "+str.from_i64(k)+": 0x"+hex(x)+")")
    false
}
// Preserve the raw FILE operand even when it precedes a completed query flag.
// Result: -1 error, 0 normal, 1 help, 2 version, 3..5 shell completions.
pub fn prescan(words: StrVec) -> i64 {
    var pos: Vec[i64] = Vec.new()
    var has_q = false
    var literal = false
    var task = 0
    var i = 1
    while i < words.len() {
        let w = words.get(i)
        let n = str.len(w)
        if !literal && w == "--" { literal = true; i += 1; continue }
        if !literal && w == "+i" { i += 1; continue }
        if literal || n < 2 || str.byte_at(w,0) != 45 { pos.push(i); i += 1; continue }
        if !valid(words,i) { return -1 }
        var takes = false
        var query = false
        var comp = false
        var k = 1
        if str.byte_at(w,1) == 45 {
            while k < n && str.byte_at(w,k) != 61 { k += 1 }
            let name = str.slice(w,0,k)
            query = name == "--query" || name == "--filter"
            comp = name == "--completions"
            takes = query || comp || name == "--color" || name == "--limit" || name == "--threads"
            if task == 0 {
                if w == "--help" || w == "--help-all" { task = 1 } else if w == "--version" { task = 2 } else if !takes && w != "--ignore-case" && w != "--case-sensitive" && w != "--exact" && w != "--no-sort" && w != "--score" && w != "--highlight" && w != "--read0" && w != "--print0" { return -2 }
            }
        } else {
            while k < n {
                let c = str.byte_at(w,k)
                k += 1
                if c == 48 || c == 110 { return -2 }
                if c == 102 || c == 106 { query = c == 102; takes = true; break }
                if c == 104 { if task == 0 { task = 1 } } else if c == 86 { if task == 0 { task = 2 } } else if c != 105 { if task == 0 { return -2 }; break }
            }
        }
        if takes && (k < n || i+1 < words.len()) {
            if query { has_q = true }
            var vals = StrVec.new()
            if k == n {
                i += 1
                if !valid(words,i) { return -1 }
                vals.push(words.get(i))
            } else { vals.push(str.slice(w,k+1,n)) }
            if comp && task == 0 {
                let v = vals.get(0)
                if v == "bash" { task = 3 } else if v == "zsh" { task = 4 } else if v == "fish" { task = 5 } else { return -2 }
            }
        }
        i += 1
    }
    var file = 1
    if has_q { file = 0 }
    for j in 0..pos.len() { if j != file && !valid(words,pos[j]) { return -1 } }
    task
}
