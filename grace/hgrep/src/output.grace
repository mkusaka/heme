use std.str
use std.collections.{Dict}
use argv
use regex
use cli
use utf

pub fn append(mut out: Bytes,d: Bytes,lo: i64,hi: i64) {
    if hi<=lo { return }
    let n = out.len()
    out.reserve(hi-lo); out.set_len(n+hi-lo); out.copy_from(n,d,lo,hi-lo)
}
pub fn term(o: Dict) -> i64 { if o.contains("null-data") { return 0 }; 10 }
fn reset(mut out: Bytes) { out.push(27); out.push_str("[0m") }
fn sgr(mut out: Bytes,code: str) {
    if code!="" { out.push(27); out.push_str("["+code+"m") }
}
fn open_color(mut out: Bytes,o: Dict,role: str) {
    reset(out)
    if o.contains(role+"bold") { sgr(out,"1") }
    if o.contains(role+"italic") { sgr(out,"3") }
    if o.contains(role+"underline") { sgr(out,"4") }
    sgr(out,o.get(role+"fg")); sgr(out,o.get(role+"bg"))
}
fn separator(mut out: Bytes,sep: str) {
    if !str.contains(sep,"\\") { out.push_str(sep); return }
    let data = cli.unescape_field_sep(sep); append(out,data,0,data.len())
}
fn field(mut out: Bytes,o: Dict,role: str,s: str) {
    if o.contains("paint") { open_color(out,o,role) }
    out.push_str(s)
    if o.contains("paint") { reset(out) }
}
pub fn path(mut out: Bytes,o: Dict,label: str,sep: str) {
    let shown = str.replace_all(label,"/",o.get_or("path-separator","/"))
    let link = o.contains("paint") && o.get_or("hyperlink-format","none")!="none"
    if link {
        out.push(27); out.push_str("]8;;file://")
        let hex = "0123456789ABCDEF"
        for j in 0..str.len(shown) {
            let c = str.byte_at(shown,j)
            if (c>=48 && c<=57) || ((c|32)>=97 && (c|32)<=122) || c==47 || c==58 || c==45 || c==46 || c==95 || c==126 { out.push(c) }
            else { out.push(37); out.push(str.byte_at(hex,c/16)); out.push(str.byte_at(hex,c%16)) }
        }
        out.push(27); out.push(92)
    }
    field(out,o,"path",shown)
    if link { out.push(27); out.push_str("]8;;"); out.push(27); out.push(92) }
    if sep=="\n" && o.contains("files") && !o.contains("null") { out.push(10) }
    else if (o.contains("null") && sep!=": ") || (sep=="\n" && o.contains("null-data")) { out.push(0) }
    else if sep=="\n" && o.contains("crlf") { out.push_str("\r\n") }
    else { separator(out,sep) }
}
pub fn prefix(mut out: Bytes,o: Dict,label: str,line: i64,col: i64,off: i64,hit: bool) {
    var sep = o.get_or("field-match-separator",":")
    if !hit { sep = o.get_or("field-context-separator","-") }
    if o.contains("show") && !o.contains("heading") { path(out,o,label,sep) }
    if o.contains("line-number") { field(out,o,"line",str.from_i64(line)); separator(out,sep) }
    if col>0 && o.contains("column") { field(out,o,"column",str.from_i64(col)); separator(out,sep) }
    if o.contains("byte-offset") { field(out,o,"offset",str.from_i64(off)); separator(out,sep) }
}
pub fn colored(mut out: Bytes,o: Dict,d: Bytes,a: i64,b: i64,paint: bool) {
    if a>=b { return }
    if paint { open_color(out,o,"match") }
    append(out,d,a,b)
    if paint { reset(out) }
}
pub fn record(mut out: Bytes,o: Dict,label: str,d: Bytes,lo: i64,hi: i64,line: i64,hit: bool,spans: Vec[i64],a: i64,b: i64,r: Vec[i64],firstCol: i64,base: i64,omit: bool) {
    let paint = o.contains("paint")
    let only = o.contains("only-matching") && b>a
    let vim = (hit || o.contains("passthru")) && o.contains("vimgrep")
    let replace = o.contains("replace") && b>a && !o.contains("multiline")
    let maxcol = argv.number(o,"max-columns",0)
    let want = paint || replace || only || vim || o.contains("column") || o.contains("stats")
    let detail = b>a && (o.contains("null-data") || want)
    var j = a; var shift = 0
    while true {
        var col = 1
        if j<b { col = spans[j]-lo+1 } else { col = 0 }
        if o.contains("multiline") && !only && !vim && hit && !o.contains("invert-match") { col = firstCol }
        var start = lo; var end = hi
        if only { start = spans[j]; end = spans[j+1] }
        var off = start
        if vim && j<b { off = spans[j] }
        if replace && !o.contains("multiline") && (only || vim) {
            col += shift; off += shift
            let slots = regex.captures(r,d,spans[j],hi)
            var rendered = Bytes.new()
            regex.expand_template_into(r,Bytes.from_str(o.get("replace")),d,slots,rendered)
            shift += rendered.len()-(spans[j+1]-spans[j])
        }
        if !omit { prefix(out,o,label,line,col,base+off,hit) }
        var body = Bytes.new(); var skip = 0
        var marks: Vec[i64] = Vec.new()
        if replace && !o.contains("multiline") {
            var t = Bytes.new(); append(t,d,lo,hi)
            let tpl = Bytes.from_str(o.get("replace"))
            var pos = 0; var k = a
            if only { k = j }
            while k<b {
                let x = spans[k]-lo
                if !only { append(body,t,pos,x) }
                let cap = regex.captures(r,t,x,t.len())
                if (paint || maxcol>0) && (!vim || k==j) { marks.push(body.len()) }
                regex.expand_template_into(r,tpl,t,cap,body)
                if (paint || maxcol>0) && (!vim || k==j) { marks.push(body.len()) }
                if only { break }
                pos = spans[k+1]-lo; k += 2
            }
            if !only { append(body,t,pos,t.len()) }
            if o.contains("trim") { while skip<body.len() && (body[skip]==32 || (body[skip]>=9 && body[skip]<=13)) { skip += 1 } }
            end = start+body.len()-skip
        } else if o.contains("trim") { while start<end && (d[start]==32 || (d[start]>=9 && d[start]<=13)) { start += 1 } }
        var extent = end-start
        if !only && !replace && hi<d.len() {
            extent += 1
            if o.contains("crlf") && d[hi]==13 && hi+1<d.len() { extent += 1 }
        }
        let long = maxcol>0 && extent>maxcol
        if long && !o.contains("max-columns-preview") {
            if hit && detail {
                var total = (b-a)/2; if !want { total = 1 }
                out.push_str("[Omitted long line with "+str.from_i64(total)+" matches]")
            }
            else if hit { out.push_str("[Omitted long matching line]") } else { out.push_str("[Omitted long context line]") }
        } else {
            if long {
                var pos = start; var left = maxcol
                while pos<end && left>0 {
                    if replace && !o.contains("multiline") { pos += utf.width(utf.decode_utf8_unit(body,skip+pos-start,body.len())) }
                    else { pos += utf.width(utf.decode_utf8_unit(d,pos,end)) }
                    left -= 1
                }
                end = pos
            }
            if replace {
                var pos = skip; var k = 0; let stop = skip+end-start
                while paint && k<marks.len() && marks[k]<stop {
                    var x = marks[k]; var y = marks[k+1]; k += 2
                    while k<marks.len() && marks[k]==y { y = marks[k+1]; k += 2 }
                    if x<pos { x = pos }; if y>stop { y = stop }
                    if y<=x { continue }
                    append(out,body,pos,x); colored(out,o,body,x,y,true); pos = y
                }
                append(out,body,pos,stop)
            } else if only { colored(out,o,d,start,end,paint) }
            else if paint && hit {
                var pos = start; var k = a
                var last = b
                if vim { k = j; last = j+2 }
                while k<last && spans[k]<end {
                    let x = spans[k]; var y = spans[k+1]; if y>end { y = end }
                    k += 2
                    while k<last && spans[k]==y && y<end { y = spans[k+1]; k += 2 }
                    if y>end { y = end }
                    if y<=pos || x==y { continue }
                    append(out,d,pos,x); var begin = x; if begin<pos { begin = pos }
                    colored(out,o,d,begin,y,true); pos = y
                }
                append(out,d,pos,end)
            } else { append(out,d,start,end) }
            if long && detail {
                var remaining = 0; var k = a; if !want { k = b }
                if replace {
                    k = 0; while k<marks.len() { if marks[k]>=skip+end-start { remaining += 1 }; k += 2 }
                } else { while k<b { if spans[k]>=end { remaining += 1 }; k += 2 } }
                if remaining==1 { out.push_str(" [... 1 more match]") }
                else { out.push_str(" [... "+str.from_i64(remaining)+" more matches]") }
            } else if long { out.push_str(" [... omitted end of long line]") }
        }
        if !only && o.contains("crlf") && hi+1==d.len() && d[hi]==13 { out.push(13) }
        if o.contains("crlf") && (long || only || hi==d.len() || d[hi]==13 || (o.contains("multiline") && hit && firstCol>0 && (want || o.contains("replace")))) { out.push(13) }
        out.push(term(o))
        j += 2
        if !(only || vim) || j>=b { break }
    }
}
