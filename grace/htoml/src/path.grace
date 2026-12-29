use std.str
use core
use core.{Parser,ch,digit,ws,bad}
use quoted
use tree
fn bracket(mut p: Parser) {
    p.at += 1; ws(mut p)
    if ch(p,0) < 0 { bad(mut p,p.at,"expected an array index after '['"); return }
    let start = p.at
    if ch(p,0) == 45 {
        p.at += 1
        if ch(p,0) < 0 { bad(mut p,p.at,"expected a digit after '-' in array index"); return }
    }
    if !digit(ch(p,0)) { bad(mut p,p.at,"expected an integer array index"); return }
    if ch(p,0) == 48 {
        if p.at > start { bad(mut p,start,"negative zero is not a valid array index"); return }
        if digit(ch(p,1)) { bad(mut p,start,"array index cannot have a leading zero"); return }
    }
    var mag = 0
    while digit(ch(p,0)) {
        let d = ch(p,0)-48
        if mag > (9223372036854775807-d)/10 { bad(mut p,start,"array index out of range"); return }
        mag = mag*10+d; p.at += 1
    }
    p.keys.push(p.b.slice_str(start,p.at-start)); p.nodes.push(1)
    ws(mut p)
    if ch(p,0) != 93 { bad(mut p,p.at,"expected ']' after array index"); return }
    p.at += 1
}
pub fn segments(mut p: Parser, assignment: bool) -> i64 {
    var end = 0
    while p.err < 0 {
        ws(mut p)
        if ch(p,0) == 43 && digit(ch(p,1)) {
            let start = p.at
            p.at += 1
            while digit(ch(p,0)) { p.at += 1 }
            p.keys.push(p.b.slice_str(start,p.at-start))
        } else { let k = quoted.key_part(mut p); p.keys.push(k) }
        p.nodes.push(0)
        while p.err < 0 {
            if p.keys.len() > 65 { bad(mut p,p.at,"path is too deep"); break }
            end = p.at; ws(mut p)
            if ch(p,0) != 91 { break }
            bracket(mut p)
        }
        if ch(p,0) != 46 { break }
        p.at += 1
    }
    if assignment {
        if ch(p,0) != 61 { bad(mut p,p.at,"expected '=' between path and value (PATH=VALUE)") }
    } else if ch(p,0) >= 0 { bad(mut p,p.at,"expected '.' between path segments") }
    end
}
pub fn validate(raw: str, label: str, old: bool, assign: bool) -> i64 {
    var p = core.init(Bytes.from_str(raw),old)
    segments(mut p,assign)
    if p.err >= 0 {
        if label != "" { eprintln(label+": "+core.location(p.b,p.err,true)+": "+p.msg) }
        return -1
    }
    p.at
}
pub fn index_of(q: Parser, i: i64, n: i64) -> i64 {
    let key = q.keys.get(i)
    if q.nodes[i] == 0 {
        if str.len(key) == 0 || (str.len(key) > 1 && str.byte_at(key,0) == 48) { return -1 }
        var idx = 0
        for j in 0..str.len(key) {
            let c = str.byte_at(key,j)
            if !digit(c) || idx > (9223372036854775807-(c-48))/10 { return -1 }
            idx = idx*10+(c-48)
        }
        return idx
    }
    let x = str.parse_i64_or(key,-1)
    if x < 0 && q.nodes[i] == 1 { return n+x }
    x
}
pub fn step(p: Parser, id: i64, q: Parser, i: i64) -> i64 {
    let kind = p.nodes[id]
    if kind < 4 && q.nodes[i] == 0 { return tree.find(p,id,q.keys.get(i)) }
    if kind == 4 || kind == 5 {
        let n = p.nodes[id+9]
        let x = index_of(q,i,n)
        if x < 0 || x >= n { return -1 }
        var item = p.nodes[id+2]
        for j in 0..x { item = p.nodes[item+4] }
        return item
    }
    -1
}
pub fn select(p: Parser, raw: str) -> i64 {
    var q = core.init(Bytes.from_str(raw),p.old == 1)
    segments(mut q,false)
    var id = 0
    for i in 0..q.keys.len() {
        id = step(p,id,q,i)
        if id < 0 { break }
    }
    id
}
