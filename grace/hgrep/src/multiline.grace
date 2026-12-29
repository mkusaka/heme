use std.collections.{Dict}
use output
use regex
use argv
use utf

pub fn newline(mut out: Bytes,o: Dict) {
    if o.contains("crlf") { out.push(13) }
    out.push(10)
}
// Only-matching splits the expansion, not the original physical lines. Every
// segment keeps the original match offset and block-relative column.
fn segments(mut out: Bytes,o: Dict,label: str,d: Bytes,start: i64,end: i64,line: i64,col: i64,off: i64) {
    var pos = start; var ln = line
    let max = argv.number(o,"max-columns",0)
    while true {
        var nl = d.find_byte(10,pos); if nl<0 || nl>end { nl = end }
        var hi = nl
        if o.contains("crlf") && hi>pos && d[hi-1]==13 { hi -= 1 }
        if hi>pos || start==end || o.contains("replace") {
            output.prefix(out,o,label,ln,col,off,true)
            if o.contains("trim") { while pos<hi && (d[pos]==32 || (d[pos]>=9 && d[pos]<=13)) { pos += 1 } }
            if max>0 && hi-pos>max {
                if o.contains("max-columns-preview") {
                    var cut = pos; var left = max
                    while cut<hi && left>0 { cut += utf.width(utf.decode_utf8_unit(d,cut,hi)); left -= 1 }
                    output.colored(out,o,d,pos,cut,o.contains("paint")); out.push_str(" [... 0 more matches]")
                } else { out.push_str("[Omitted long matching line]") }
            } else { output.colored(out,o,d,pos,hi,o.contains("paint")) }
            newline(out,o)
        }
        if nl+1>=end { break }
        pos = nl+1; ln += 1
    }
}
pub fn only(mut out: Bytes,o: Dict,label: str,d: Bytes,lo: i64,line: i64,all: Vec[i64],a: i64,b: i64,r: Vec[i64]) {
    var j = a; var ln = line; var pos = lo
    let tpl = Bytes.from_str(o.get("replace"))
    while j<b {
        let x = all[j]; let y = all[j+1]
        while pos<x { if d[pos]==10 { ln += 1 }; pos += 1 }
        if o.contains("replace") {
            var body = Bytes.new()
            let cap = regex.captures(r,d,x,d.len())
            regex.expand_template_into(r,tpl,d,cap,body)
            segments(out,o,label,body,0,body.len(),ln,x-lo+1,x)
        } else { segments(out,o,label,d,x,y,ln,x-lo+1,x) }
        j += 2
    }
}
// Expand each original span exactly once, then split and clip the new spans
// for coloring. A swallowed terminator joins adjacent replacement blocks.
pub fn replace(mut out: Bytes,o: Dict,label: str,d: Bytes,lo: i64,end: i64,line: i64,all: Vec[i64],a: i64,b: i64,r: Vec[i64],opened: bool) -> bool {
    let tpl = Bytes.from_str(o.get("replace"))
    var body = Bytes.with_capacity(end-lo); var marks: Vec[i64] = Vec.new()
    var j = a; var at = lo
    while j<b {
        let x = all[j]; output.append(body,d,at,x)
        marks.push(body.len())
        let cap = regex.captures(r,d,x,d.len())
        regex.expand_template_into(r,tpl,d,cap,body)
        marks.push(body.len()); at = all[j+1]; j += 2
    }
    output.append(body,d,at,end)
    if body.len()==0 { return opened }
    var col = 0; if marks.len()>0 { col = marks[0]+1 }
    var pos = 0; var ln = line; j = 0
    while pos<body.len() {
        var nl = body.find_byte(10,pos); if nl<0 { nl = body.len() }
        var hi = nl; if o.contains("crlf") && hi>pos && body[hi-1]==13 { hi -= 1 }
        var clips: Vec[i64] = Vec.new()
        while j<marks.len() && marks[j]<=hi {
            var x = marks[j]; var y = marks[j+1]
            if x<pos { x = pos }; if y>hi { y = hi }
            if y>x || marks[j]==marks[j+1] { clips.push(x); clips.push(y) }
            if marks[j+1]>nl { break }; j += 2
        }
        output.record(out,o,label,body,pos,hi,ln,true,clips,0,clips.len(),r,col,lo,opened && pos==0)
        if nl==body.len() {
            var size = out.len()-1
            if o.contains("crlf") && size>0 && out[size-1]==13 { size -= 1 }
            out.set_len(size); return true
        }
        pos = nl+1; ln += 1
    }
    false
}
