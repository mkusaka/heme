use std.str
use core.{Parser}
use cst
use cst.{append_span,skip,trim,content,end,section_start}

// The spelling of every quoted segment is significant to the formatter.
fn keys(b: Bytes, a: i64, z: i64, mut out: Bytes) {
    var q = 0
    var i = a
    while i < z {
        let c = b[i]; i += 1
        if q == 0 {
            if cst.hws(c) || c == 61 { continue }
            if c == 34 || c == 39 { q = c }
        } else if c == q { q = 0 } else if q == 34 && c == 92 {
            out.push(c); out.push(b[i]); i += 1; continue
        }
        out.push(c)
    }
}
fn sort_key(p: Parser, id: i64) -> str {
    if id <= 0 { return "" }
    let parent = p.nodes[id+1]
    let prefix = sort_key(p,parent)
    if p.nodes[parent] == 4 {
        let index = str.from_i64(id)
        return prefix+str.repeat("0",20-str.len(index))+index+"\u{1}"
    }
    prefix+p.keys.get(id/12)+"\u{1}"
}
fn order(p: Parser, items: Vec[i64], sort: bool) -> Vec[i64] {
    var v: Vec[i64] = Vec.with_capacity(items.len())
    var names = StrVec.new()
    let n = items.len()
    for i in 0..n { v.push(i) }
    if !sort || n < 2 { return v }
    for i in 0..n { names.push(sort_key(p,items[i])) }
    // Stable indirect merge sort; StrVec.sort would lose source positions.
    var scratch: Vec[i64] = Vec.zeroed(n)
    var width = 1
    while width < n {
        var a = 0
        while a < n {
            var mid = a+width; if mid > n { mid = n }
            var z = mid+width; if z > n { z = n }
            var left = a; var right = mid
            for j in a..z {
                if right == z || (left < mid && str.cmp(names.get(v[left]),names.get(v[right])) <= 0) {
                    scratch[j] = v[left]; left += 1
                } else { scratch[j] = v[right]; right += 1 }
            }
            a = z
        }
        for i in 0..n { v[i] = scratch[i] }
        width = width*2
    }
    v
}
fn trivia(b: Bytes, a: i64, z: i64, indent: str, leading: bool, trailing: bool, mut out: Bytes) {
    var i = a
    var allow = leading
    var blank = false
    while i < z {
        let x = skip(b,i)
        if x >= z { break }
        if b[x] == 35 {
            if blank { out.push(10) }
            out.push_str(indent); append_span(mut out,b,x,trim(b,content(b,x))); out.push(10)
            blank = false; allow = true
        } else if allow { blank = true }
        i = end(b,i)
    }
    if blank && trailing { out.push(10) }
}
fn inline_comment(b: Bytes, pos: i64, stop: i64, mut out: Bytes) -> bool {
    let x = skip(b,pos)
    if x >= stop || b[x] != 35 { return false }
    out.push(32); append_span(mut out,b,x,trim(b,content(b,x)))
    true
}
fn post(b: Bytes, z: i64, comma: i64, limit: i64, indent: str, mut out: Bytes) {
    let same = inline_comment(b,z,limit,mut out)
    if comma >= 0 && !same { inline_comment(b,comma+1,limit,mut out) }
    out.push(10)
    if comma >= 0 {
        trivia(b,end(b,z),comma,indent,false,false,mut out)
        let x = skip(b,comma+1)
        if same && x < limit && b[x] == 35 {
            out.push_str(indent); append_span(mut out,b,x,trim(b,content(b,x))); out.push(10)
        }
    }
}
// A newline inside an empty child vanishes when that child is compacted.
fn has_newline(p: Parser, id: i64) -> bool {
    let a = p.nodes[id+6]
    let z = p.nodes[id+7]
    let lf = p.b.find_byte(10,a)
    if lf < 0 || lf >= z { return false }
    if p.nodes[id] >= 6 { return true }
    let children = cst.members(p,id)
    if children.len() == 0 {
        let hash = p.b.find_byte(35,a)
        return hash >= 0 && hash < z
    }
    if cst.multiline(p,id,children) { return true }
    for j in 0..children.len() { if has_newline(p,children[j]) { return true } }
    false
}
fn value(p: Parser, id: i64, depth: i64, step: i64, sort: bool, mut out: Bytes) {
    let a = p.nodes[id+6]
    let z = p.nodes[id+7]
    if p.nodes[id] >= 6 {
        out.push_str(str.replace_all(p.b.slice_str(a,z-a),"\r\n","\n")); return
    }
    let inline = p.nodes[id] == 3
    let items = cst.members(p,id)
    let n = items.len()
    let sorted = inline && sort
    let indices = order(p,items,sorted)
    var multi = cst.multiline(p,id,items)
    if n == 0 {
        let hash = p.b.find_byte(35,a)
        multi = hash >= 0 && hash < z
    } else if !inline && !multi {
        for j in 0..n { if has_newline(p,items[j]) { multi = true; break } }
    }
    out.push(p.b[a])
    var child = depth
    if multi { out.push(10); child += 1 } else if inline && n > 0 { out.push(32) }
    let indent = str.repeat(" ",child*step)
    var lead: Vec[i64] = Vec.new()
    var commas: Vec[i64] = Vec.new()
    var pos = a+1
    if multi {
        for j in 0..n {
            let item = items[j]
            lead.push(pos)
            let last = p.nodes[item+7]
            var limit = z-1
            if j+1 < n { limit = p.nodes[items[j+1]+5] }
            let comma = cst.comma(p.b,last,limit)
            commas.push(comma)
            pos = last
            if comma >= 0 { pos = comma+1 }
            let x = skip(p.b,pos)
            if x < limit && (p.b[x] == 35 || p.b[x] == 10 || p.b[x] == 13) { pos = end(p.b,x) }
        }
    }
    for t in 0..n {
        let j = indices[t]
        let item = items[j]
        if multi {
            trivia(p.b,lead[j],p.nodes[item+5],indent,t > 0 && !sorted,true,mut out)
            out.push_str(indent)
        } else if t > 0 { out.push_str(", ") }
        if inline { keys(p.b,p.nodes[item+5],p.nodes[item+6],mut out); out.push_str(" = ") }
        value(p,item,child,step,sort,mut out)
        if multi {
            out.push(44)
            var limit = z-1
            if j+1 < n { limit = p.nodes[items[j+1]+5] }
            post(p.b,p.nodes[item+7],commas[j],limit,indent,mut out)
        }
    }
    if multi {
        trivia(p.b,pos,z-1,indent,n > 0,false,mut out)
        out.push_str(str.repeat(" ",depth*step))
    } else if inline && n > 0 { out.push(32) }
    out.push(p.b[z-1])
}
fn entry(p: Parser, id: i64, step: i64, sort: bool, mut out: Bytes) {
    let z = p.nodes[id+7]
    if p.nodes[id] == 2 { keys(p.b,p.nodes[id+5],z,mut out) }
    else {
        keys(p.b,p.nodes[id+5],p.nodes[id+6],mut out); out.push_str(" = ")
        value(p,id,0,step,sort,mut out)
    }
    inline_comment(p.b,z,p.b.len(),mut out); out.push(10)
}
fn section(p: Parser, first: i64, stop: i64, step: i64, sort: bool, mut out: Bytes) {
    var pos = 0
    var from = first
    var limit = p.b.len()
    if stop < p.stmts.len() { limit = section_start(p,p.stmts[stop]) }
    if first >= 0 {
        let header = p.stmts[first]
        trivia(p.b,section_start(p,header),p.nodes[header+11],"",false,false,mut out)
        entry(p,header,step,sort,mut out)
        pos = end(p.b,p.nodes[header+7])
    }
    from += 1
    if !sort || from == stop {
        for j in from..stop {
            let id = p.stmts[j]
            trivia(p.b,pos,p.nodes[id+11],"",j > from,true,mut out)
            entry(p,id,step,sort,mut out); pos = end(p.b,p.nodes[id+7])
        }
        trivia(p.b,pos,limit,"",from < stop,false,mut out)
        return
    }
    var items: Vec[i64] = Vec.new()
    var tail = Bytes.new()
    for j in from..stop {
        let id = p.stmts[j]; items.push(id)
        let before = section_start(p,id)
        if j == from {
            let size = out.len()
            trivia(p.b,pos,before,"",false,false,mut out)
            if out.len() > size { out.push(10) }
        } else { trivia(p.b,pos,before,"",false,false,mut tail) }
        pos = end(p.b,p.nodes[id+7])
    }
    let indices = order(p,items,true)
    for j in 0..indices.len() {
        let id = items[indices[j]]
        trivia(p.b,section_start(p,id),p.nodes[id+11],"",false,false,mut out)
        entry(p,id,step,true,mut out)
    }
    trivia(p.b,pos,limit,"",false,false,mut tail)
    if tail.len() > 0 { out.push(10); out.push_str(tail.to_str()) }
}
pub fn format(p: Parser, step: i64, sort: bool, mut out: Bytes) {
    var starts: Vec[i64] = Vec.new()
    var headers: Vec[i64] = Vec.new()
    for i in 0..p.stmts.len() {
        let id = p.stmts[i]
        if p.nodes[id] == 2 { starts.push(i); headers.push(id) }
    }
    starts.push(p.stmts.len())
    section(p,-1,starts[0],step,sort,mut out)
    let indices = order(p,headers,sort)
    for i in 0..indices.len() {
        let j = indices[i]
        if out.len() > 0 { out.push(10) }
        section(p,starts[j],starts[j+1],step,sort,mut out)
    }
}
