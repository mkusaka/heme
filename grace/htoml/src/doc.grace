use core
use core.{Parser,ch,bad,ws}
use argv
use tree
use quoted
use scalar

fn statement(mut p: Parser, owner: i64, header: bool, array: bool, depth: i64) -> i64 {
    var parent = owner
    var parts = 0
    let start = p.at
    while p.err < 0 {
        ws(mut p)
        let pos = p.at
        let key = quoted.key_part(mut p)
        if p.err >= 0 { break }
        ws(mut p)
        let more = ch(p,0) == 46
        if more || header {
            parts += 1
            if !header && (parts >= 64 || depth+parts > 64) { bad(mut p,p.at,"a key nests deeper than 64 levels"); break }
            if !more {
                if ch(p,0) != 93 { bad(mut p,p.at,"expected ']' to close the table header"); break }
                p.at += 1
                if array {
                    if ch(p,0) != 93 { bad(mut p,p.at,"expected ']]' to close the array-of-tables header"); break }
                    p.at += 1
                }
            }
            parent = tree.step(mut p,parent,key,pos,header,!more,array)
            if p.nodes[parent+10] > 64 { bad(mut p,pos,"document nests deeper than 64 levels") }
            if !more { return parent }
            p.at += 1
        } else {
            if ch(p,0) != 61 { bad(mut p,p.at,"expected '=' after a key"); break }
            p.at += 1; ws(mut p)
            let duplicate = tree.find(p,parent,key) >= 0
            let id = tree.add(mut p,parent,key,start,6)
            value(mut p,id,depth+parts)
            if duplicate { bad(mut p,pos,"duplicate key") }
            return id
        }
    }
    0
}
fn contents(mut p: Parser, id: i64, depth: i64, inline: bool) {
    if depth >= 64 { bad(mut p,p.at,"value nests deeper than 64 levels"); return }
    var close = 93
    if inline { close = 125; p.nodes[id] = 3 } else { p.nodes[id] = 5 }
    p.at += 1
    var comma = false
    let strict = inline && p.old == 1
    while p.err < 0 {
        if strict { ws(mut p) } else { core.skip(mut p) }
        let c = ch(p,0)
        if c == close {
            if strict && comma { bad(mut p,p.at,"an inline table cannot have a trailing comma") }
            p.at += 1; return
        }
        if c < 0 { break }
        if strict && comma && (c == 10 || (c == 13 && ch(p,1) == 10)) { bad(mut p,p.at,"inline tables must stay on one line"); return }
        if inline { statement(mut p,id,false,false,depth+1) } else {
            let item = tree.add(mut p,id,"",p.at,6)
            value(mut p,item,depth+1)
        }
        if p.err >= 0 { return }
        if strict { ws(mut p) } else { core.skip(mut p) }
        let sep = ch(p,0)
        if sep == close { p.at += 1; return }
        if sep < 0 { break }
        if sep != 44 {
            if strict { bad(mut p,p.at,"inline tables must stay on one line and end with '}'") }
            else if inline { bad(mut p,p.at,"expected ',' or '}' in an inline table") }
            else { bad(mut p,p.at,"expected ',' or ']' in an array") }
            return
        }
        p.at += 1; comma = true
    }
    if inline { bad(mut p,p.at,"unterminated inline table") } else { bad(mut p,p.at,"unterminated array") }
}
pub fn value(mut p: Parser, id: i64, depth: i64) {
    let c = ch(p,0)
    if c == 91 || c == 123 { contents(mut p,id,depth,c == 123) } else {
        var kind = 6
        if p.spans_only == 1 {
            if c == 34 || c == 39 { quoted.string_body(mut p,true) } else { scalar.scan_scalar(mut p,mut kind) }
        } else {
            p.nodes[id+8] = p.vals.len()
            if c == 34 || c == 39 { p.vals.push(quoted.string_body(mut p,true)) } else {
                let s = scalar.scan_scalar(mut p,mut kind)
                p.vals.push(s)
            }
        }
        p.nodes[id] = kind
    }
    p.nodes[id+7] = p.at
}
pub fn parse(mut p: Parser) {
    let invalid = argv.invalid_at(p.b)
    if invalid >= 0 { bad(mut p,invalid,"input is not valid UTF-8"); return }
    var current = tree.add(mut p,-1,"",0,0)
    while p.err < 0 && p.at < p.b.len() {
        let line = p.at
        ws(mut p)
        if ch(p,0) == 35 { core.comment(mut p) }
        if core.nl(mut p) { continue }
        if p.at >= p.b.len() || p.err >= 0 { break }
        let start = p.at
        var id = 0
        if ch(p,0) == 91 {
            p.at += 1
            let array = ch(p,0) == 91
            if array { p.at += 1 }
            current = statement(mut p,0,true,array,0)
            id = current
            p.nodes[id+5] = start; p.nodes[id+6] = start; p.nodes[id+7] = p.at
        } else { id = statement(mut p,current,false,false,p.nodes[current+10]) }
        if p.err >= 0 { return }
        p.nodes[id+11] = line; p.stmts.push(id)
        ws(mut p); core.comment(mut p)
        if p.at < p.b.len() && !core.nl(mut p) { bad(mut p,p.at,"expected a newline after the statement") }
    }
}
