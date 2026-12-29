use std.str
use core
use core.{Parser}
use cli.{Options}
use cst
use path
use doc
use quoted
use sections
use containers

fn prepare(raw: str, old: bool, label: str, mut values: StrVec) -> bool {
    var input = core.init(Bytes.from_str(raw),old)
    let a = cst.skip(input.b,0)
    let z = cst.trim(input.b,input.b.len())
    if a >= z { core.bad(mut input,0,"expected a TOML value") } else {
        let text = input.b.slice_str(a,z-a)
        var probe = core.init(Bytes.from_str("_ = "+text),old)
        doc.parse(mut probe)
        if probe.err >= 0 { core.bad(mut input,a+probe.err-4,probe.msg) }
        else {
            let tail = cst.skip(probe.b,probe.nodes[probe.stmts[0]+7])
            if tail < probe.b.len() { core.bad(mut input,a+tail-4,"unexpected trailing content after TOML value") }
            else { values.push(text); return true }
        }
    }
    eprintln(core.diagnostic(input,label)); false
}
fn conflict(label: str, target: str, msg: str) -> i64 {
    eprintln("htoml: "+label+": `"+target+"`: "+msg); 2
}
fn existing(label: str, target: str, kind: str) -> i64 {
    conflict(label,target,"path '"+target+"' is an existing "+kind+"; set a key inside it or delete it first")
}
fn apply(p: Parser, o: Options, label: str, j: i64, mut out: Bytes) -> i64 {
    let op = o.ops.get(j)
    let expr = o.expr.get(j)
    let del = op == "del"
    var q = core.init(Bytes.from_str(expr),o.old == 1)
    let stop = path.segments(mut q,!del)
    var target = expr
    var values = StrVec.new()
    if !del {
        target = str.slice(expr,0,stop)
        let v = str.slice(expr,q.at+1,str.len(expr))
        if op == "set-str" || o.raw == 1 { values.push(quoted.raw(v)) }
        else if !prepare(v,o.old == 1,label,mut values) { return 2 }
    }
    var id = 0
    var owner = 0
    var consumed = 0
    var dotted = false
    let n = q.keys.len()
    for i in 0..n {
        let k = p.nodes[id]
        if k == 2 || k == 3 || id == 0 { owner = id; consumed = i; dotted = false }
        if k == 1 { dotted = true }
        let next = path.step(p,id,q,i)
        if next < 0 {
            if del {
                if o.ignore == 1 { cst.append_span(mut out,p.b,0,p.b.len()); return 0 }
                eprintln("htoml: no value at `"+expr+"`"); return 1
            }
            if k >= 6 { return conflict(label,target,"cannot traverse through scalar value") }
            if k == 4 || k == 5 {
                let key = q.keys.get(i)
                if q.nodes[i] == 0 && path.index_of(q,i,p.nodes[id+9]) < 0 { return conflict(label,target,"cannot index array with non-integer key '"+key+"'") }
                return conflict(label,target,"array index "+key+" out of bounds (length "+str.from_i64(p.nodes[id+9])+")")
            }
            if k == 3 && q.nodes[i] == 1 { return conflict(label,target,"cannot index inline table as an array") }
            for u in i..n {
                if q.nodes[u] == 1 { return conflict(label,target,"cannot create array element ["+q.keys.get(u)+"] under non-existent container") }
            }
            if p.nodes[owner] == 3 {
                containers.insert(p,owner,cst.join(q,consumed,n)+" = "+values.get(0),mut out)
            } else { sections.insert(p,q,owner,consumed,dotted,values.get(0),mut out) }
            return 0
        }
        id = next
    }
    let kind = p.nodes[id]
    if del {
        var parent = p.nodes[id+1]
        while parent > 0 && p.nodes[parent] == 1 { parent = p.nodes[parent+1] }
        if p.nodes[parent] == 3 || p.nodes[parent] == 5 { containers.remove(p,parent,id,mut out) }
        else { sections.remove(p,id,mut out) }
        return 0
    }
    if kind == 2 { return existing(label,target,"table section") }
    if kind == 4 || kind == 0 { return existing(label,target,"table or array of tables") }
    if kind == 1 {
        if p.nodes[owner] == 3 { return conflict(label,target,"cannot overwrite dotted sub-table inside an inline table directly") }
        return existing(label,target,"table")
    }
    cst.splice(mut out,p.b,p.nodes[id+6],p.nodes[id+7],values.get(0))
    0
}
// Reparse structural edits before resolving the next operation. Never publish
// a partially edited document, even when the last value fails validation.
pub fn edit_bytes(p: Parser, o: Options, label: str, mut out: Bytes) -> i64 {
    var updated = core.init(Bytes.new(),o.old == 1)
    updated.spans_only = 1
    var scratch = Bytes.with_capacity(p.b.len()+64)
    for j in 0..o.ops.len() {
        var code = 0
        if j == 0 {
            code = apply(p,o,label,j,mut out)
            core.reset(mut updated,out)
        } else if j%2 == 1 {
            scratch.clear()
            code = apply(updated,o,label,j,mut scratch)
            core.reset(mut updated,scratch)
        } else {
            out.clear()
            code = apply(updated,o,label,j,mut out)
            core.reset(mut updated,out)
        }
        if code != 0 { return code }
        doc.parse(mut updated)
        if updated.err >= 0 { eprintln(core.diagnostic(updated,label)); return 2 }
    }
    if o.ops.len() == 0 { cst.append_span(mut out,p.b,0,p.b.len()) }
    else if o.ops.len()%2 == 0 { out.clear(); cst.append_span(mut out,scratch,0,scratch.len()) }
    0
}
