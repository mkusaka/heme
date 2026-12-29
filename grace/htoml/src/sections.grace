use core.{Parser}
use cst
use cst.{append_span,splice,section_start,ancestor,blank_before,end}

fn insert_entry(p: Parser, section: i64, kv: str, mut out: Bytes) {
    let nl = cst.eol(p.b)
    var at = p.b.len()
    var active = section == 0
    var last = -1
    var extra = false
    for i in 0..p.stmts.len() {
        let id = p.stmts[i]
        if p.nodes[id] == 2 {
            if active {
                if last < 0 { at = section_start(p,id); extra = true }
                break
            }
            active = section == id
        }
        if active { last = id; at = end(p.b,p.nodes[id+7]) }
    }
    append_span(mut out,p.b,0,at)
    if at > 0 && p.b[at-1] != 10 { out.push_str(nl) }
    if last >= 0 && p.nodes[last] != 2 { append_span(mut out,p.b,p.nodes[last+11],p.nodes[last+5]) }
    out.push_str(kv); out.push_str(nl)
    if extra { out.push_str(nl) }
    append_span(mut out,p.b,at,p.b.len())
}
fn insert_table(p: Parser, owner: i64, header: str, kv: str, mut out: Bytes) {
    var at = p.b.len()
    var parent = owner
    while parent > 0 && p.nodes[parent] != 4 { parent = p.nodes[parent+1] }
    if parent > 0 {
        var after = false
        for i in 0..p.stmts.len() {
            let id = p.stmts[i]
            if p.nodes[id] != 2 { continue }
            if ancestor(p,id,owner) { after = true; at = p.b.len() }
            else if after { at = section_start(p,id); after = false }
        }
    }
    let nl = cst.eol(p.b)
    append_span(mut out,p.b,0,at)
    if at > 0 {
        if p.b[at-1] != 10 { out.push_str(nl) }
        if blank_before(p.b,at) == at { out.push_str(nl) }
    }
    out.push_str("["+header+"]"+nl+kv+nl)
    if at < p.b.len() && cst.skip(p.b,at) != cst.content(p.b,at) { out.push_str(nl) }
    append_span(mut out,p.b,at,p.b.len())
}
pub fn insert(p: Parser, q: Parser, owner: i64, consumed: i64, dotted: bool, value: str, mut out: Bytes) {
    let n = q.keys.len()
    if consumed+1 == n || dotted {
        insert_entry(p,owner,cst.join(q,consumed,n)+" = "+value,mut out)
    } else {
        var head = StrVec.new()
        var id = 0
        for i in 0..n-1 {
            if id < 0 || p.nodes[id] != 4 { head.push(cst.key(q.keys.get(i))) }
            if i+1 == consumed { id = owner } else if i+1 > consumed { id = -1 } else {
                id = owner
                for j in i+1..consumed { id = p.nodes[id+1] }
            }
        }
        insert_table(p,owner,head.join("."),cst.key(q.keys.get(n-1))+" = "+value,mut out)
    }
}
pub fn remove(p: Parser, target: i64, mut out: Bytes) {
    var cursor = 0
    var i = 0
    while i < p.stmts.len() {
        let id = p.stmts[i]
        i += 1
        if !ancestor(p,id,target) { continue }
        var a = p.nodes[id+11]
        var z = end(p.b,p.nodes[id+7])
        if p.nodes[id] == 2 {
            a = section_start(p,id)
            while i < p.stmts.len() && p.nodes[p.stmts[i]] != 2 { i += 1 }
            while i < p.stmts.len() && ancestor(p,p.stmts[i],target) { i += 1 }
            if i < p.stmts.len() { z = section_start(p,p.stmts[i]) }
            else { z = p.b.len(); a = blank_before(p.b,a) }
        } else if z < p.b.len() && blank_before(p.b,a) < a && cst.skip(p.b,z) == cst.content(p.b,z) { z = end(p.b,z) }
        append_span(mut out,p.b,cursor,a); cursor = z
    }
    append_span(mut out,p.b,cursor,p.b.len())
}
