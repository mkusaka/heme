use std.str
use core.{Parser,bad}
// Flat preorder arena: kind, parent, first, last, next, key position,
// value start/end, payload index, child count, depth, statement line start.
// Kinds: implicit/dotted/header/inline tables 0..3, AoT 4, array 5,
// string/bool/integer/float/time/date/local datetime/offset datetime 6..13.
pub fn find(p: Parser, parent: i64, key: str) -> i64 {
    // Promote broad tables once. The first gets a reusable unprefixed map.
    if parent == p.wide { return p.direct.get_or(key,-1) }
    if p.nodes[parent+9] > 8 { return p.lookup.get_or(str.from_i64(parent)+":"+key,-1) }
    var child = p.nodes[parent+2]
    while child >= 0 {
        if p.keys.get(child/12) == key { return child }
        child = p.nodes[child+4]
    }
    -1
}
fn index_key(mut p: Parser, parent: i64, key: str, id: i64) {
    if parent == p.wide { p.direct.insert(key,id) }
    else { p.lookup.insert(str.from_i64(parent)+":"+key,id) }
}
pub fn add(mut p: Parser, parent: i64, key: str, pos: i64, kind: i64) -> i64 {
    let id = p.nodes.len()
    var depth = 0
    if parent >= 0 {
        depth = p.nodes[parent+10]+1
        let tail = p.nodes[parent+3]
        if tail < 0 { p.nodes[parent+2] = id } else { p.nodes[tail+4] = id }
        p.nodes[parent+3] = id
        p.nodes[parent+9] = p.nodes[parent+9]+1
        if p.nodes[parent] < 4 && p.nodes[parent+9] > 8 {
            if p.nodes[parent+9] == 9 {
                if p.wide < 0 { p.wide = parent }
                var child = p.nodes[parent+2]
                while child != id {
                    index_key(mut p,parent,p.keys.get(child/12),child)
                    child = p.nodes[child+4]
                }
            }
            index_key(mut p,parent,key,id)
        }
    }
    p.keys.push(key)
    p.nodes.push(kind); p.nodes.push(parent); p.nodes.push(-1); p.nodes.push(-1); p.nodes.push(-1)
    p.nodes.push(pos); p.nodes.push(p.at); p.nodes.push(p.at); p.nodes.push(-1)
    p.nodes.push(0); p.nodes.push(depth); p.nodes.push(-1)
    id
}
pub fn step(mut p: Parser, parent: i64, key: str, pos: i64, header: bool, end: bool, array: bool) -> i64 {
    var id = find(p,parent,key)
    if id < 0 {
        var kind = 0
        if !header { kind = 1 } else if end && array { kind = 4 }
        id = add(mut p,parent,key,pos,kind)
    }
    let k = p.nodes[id]
    if k >= 6 { bad(mut p,pos,"cannot open a table under a plain value") }
    else if k == 3 || k == 5 { bad(mut p,pos,"cannot extend an inline table or array") }
    else if !header {
        if k == 4 { bad(mut p,pos,"cannot extend an array of tables with a dotted key") }
        else if k == 2 { bad(mut p,pos,"cannot extend an already-defined table with a dotted key") }
        else { p.nodes[id] = 1 }
    } else if k == 4 {
        if !end { return p.nodes[id+3] }
        if !array { bad(mut p,pos,"cannot redefine an array of tables as a table") }
        else { return add(mut p,id,"",pos,2) }
    } else if end {
        if k != 0 || array { bad(mut p,pos,"table is defined more than once") }
        p.nodes[id] = 2
    }
    id
}
