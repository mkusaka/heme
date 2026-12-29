use core.{Parser}
use cst
use cst.{start,end,content,skip,trim,append_span,splice}

pub fn insert(p: Parser, id: i64, kv: str, mut out: Bytes) {
    let items = cst.members(p,id)
    let open = p.nodes[id+6]
    let close = p.nodes[id+7]-1
    let multi = cst.multiline(p,id,items)
    let nl = cst.eol(p.b)
    let first = start(p.b,open)
    let indent = p.b.slice_str(first,skip(p.b,first)-first)
    if items.len() == 0 {
        if multi {
            let at = start(p.b,close)
            splice(mut out,p.b,at,at,indent+"  "+kv+","+nl)
        } else { splice(mut out,p.b,open+1,close," "+kv+" ") }
        return
    }
    let last = items[items.len()-1]
    let z = p.nodes[last+7]
    let comma = cst.comma(p.b,z,close)
    if !multi {
        if comma >= 0 { splice(mut out,p.b,comma+1,comma+1," "+kv+",") }
        else { splice(mut out,p.b,z,z,", "+kv) }
        return
    }
    let line = start(p.b,p.nodes[last+5])
    var entry = StringBuilder.new()
    if line == first { entry.push_str(indent+"  ") } else if skip(p.b,line) == line { entry.push_str("  ") } else { entry.push_str(p.b.slice_str(line,skip(p.b,line)-line)) }
    entry.push_str(kv+","+nl)
    append_span(mut out,p.b,0,z)
    var at = end(p.b,z)
    if comma < 0 { out.push(44) } else { at = end(p.b,comma) }
    if at > close {
        append_span(mut out,p.b,z,trim(p.b,close)); out.push_str(nl); out.push_str(entry.finish()); out.push_str(indent)
        append_span(mut out,p.b,close,p.b.len())
    } else {
        append_span(mut out,p.b,z,at); out.push_str(entry.finish()); append_span(mut out,p.b,at,p.b.len())
    }
}
fn run_range(b: Bytes, a: i64, z: i64, close: i64, indent: i64, mut ranges: Vec[i64]) {
    let ls = start(b,a)
    let ce = content(b,z)
    let owns = skip(b,ls) >= a
    if skip(b,z) >= ce {
        if owns { ranges.push(ls); ranges.push(end(b,z)) } else { ranges.push(trim(b,a)); ranges.push(ce) }
    } else {
        let e = skip(b,z)
        if owns && e == close && ls+indent < a { ranges.push(ls+indent) } else { ranges.push(a) }
        ranges.push(e)
    }
}
fn comment_end(b: Bytes, i: i64, limit: i64) -> i64 {
    let k = skip(b,i)
    if k < limit && b[k] == 35 { return content(b,k) }
    i
}
pub fn remove(p: Parser, id: i64, target: i64, mut out: Bytes) {
    let items = cst.members(p,id)
    let n = items.len()
    let open = p.nodes[id+6]
    let close = p.nodes[id+7]-1
    let ls = start(p.b,open)
    let indent = skip(p.b,ls)-ls
    let multi = cst.multiline(p,id,items)
    var ranges: Vec[i64] = Vec.new()
    var i = 0
    var prev = -1
    var count = 0
    var has_comments = false
    var cursor = open+1
    while i < n {
        let item = items[i]
        let a = p.nodes[item+5]
        if !cst.ancestor(p,item,target) {
            prev = cst.comma(p.b,p.nodes[item+7],close)
            cursor = p.nodes[item+7]; i += 1; continue
        }
        let hash = p.b.find_byte(35,cursor)
        if hash >= 0 && hash < a { has_comments = true }
        var z = p.nodes[item+7]
        count += 1; i += 1
        while i < n && cst.ancestor(p,items[i],target) && (!multi || end(p.b,z) > p.nodes[items[i]+5]) {
            z = p.nodes[items[i]+7]; count += 1; i += 1
        }
        var next = close
        if i < n { next = p.nodes[items[i]+5] }
        let comma = cst.comma(p.b,z,next)
        var tail = comment_end(p.b,z,next)
        let h = p.b.find_byte(35,tail)
        if comma >= 0 && h >= 0 && h < comma {
            has_comments = true
            run_range(p.b,a,tail,close,indent,mut ranges)
            tail = comment_end(p.b,comma+1,next)
            run_range(p.b,comma,tail,close,indent,mut ranges)
        } else {
            if comma >= 0 { tail = comment_end(p.b,comma+1,next) }
            if !multi {
                if i == n && prev >= 0 { ranges.push(prev); ranges.push(tail) } else { ranges.push(a); ranges.push(next) }
            } else if i == n && prev >= 0 && skip(p.b,prev+1) == a {
                if skip(p.b,start(p.b,prev)) == prev { run_range(p.b,prev,tail,close,indent,mut ranges) }
                else { ranges.push(prev); ranges.push(tail) }
            } else { run_range(p.b,a,tail,close,indent,mut ranges) }
        }
        cursor = tail
    }
    let last_hash = p.b.find_byte(35,cursor)
    if count == n && !has_comments && !(last_hash >= 0 && last_hash < close) {
        splice(mut out,p.b,open+1,close,""); return
    }
    var offset = 0
    for j in 0..ranges.len()/2 {
        append_span(mut out,p.b,offset,ranges[j*2]); offset = ranges[j*2+1]
    }
    append_span(mut out,p.b,offset,p.b.len())
}
