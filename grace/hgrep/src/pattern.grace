use std.str
use std.collections.{Dict}
use regex
use argv
use utf
use ucd

pub fn escape_regex(p: str) -> str {
    var out = StringBuilder.new()
    for i in 0..str.len(p) {
        let x = str.byte_at(p,i)
        if x<128 && str.contains("\\.^$*+?()[]{}|",str.slice(p,i,i+1)) { out.push_byte(92) }
        out.push_byte(x)
    }
    out.finish()
}
fn has_upper_literal(p: str) -> bool {
    let d = Bytes.from_str(p)
    var i = 0
    while i<d.len() {
        let c = utf.decode_utf8_unit(d,i,d.len())
        if c>=65 && c<=90 { return true }
        if c>=128 && ucd.has(ucd.property("Lu"),c) { return true }
        i += utf.width(c)
    }
    false
}
fn needs_pcre(text: str) -> bool {
    if str.contains(text,"(?=") || str.contains(text,"(?!") || str.contains(text,"(?<=" ) || str.contains(text,"(?<!") || str.contains(text,"(?>") { return true }
    let d = Bytes.from_str(text)
    for i in 1..d.len() { if d[i-1]==92 && str.contains("123456789kgKXGhRZQ",d.slice_str(i,1)) { return true } }
    false
}
pub fn compile(mut o: Dict,pats: StrVec) -> Vec[i64] {
    var parts = StrVec.new()
    var upper = false
    for i in 0..pats.len() {
        let p = pats.get(i)
        if !str.is_valid_utf8(p) { argv.fault("pattern given is not valid UTF-8") }
        if o.get("case")=="smart-case" && has_upper_literal(p) { upper = true }
        var s = p
        if o.contains("fixed-strings") { s = escape_regex(p) }
        if pats.len()>1 {
            if !o.contains("multiline") && !o.contains("null-data") {
                var at = str.find(s,"\\n"); if at<0 { at = str.find(s,"\n") }
                if at>=0 && (at==0 || str.byte_at(s,at-1)!=92) { argv.fault("regex: the literal \"\\n\" is not allowed in a pattern (bytes "+str.from_i64(at)+".."+str.from_i64(at+1)+")") }
            }
            s = "(?:"+s+")"
        }
        parts.push(s)
    }
    var text = parts.join("|")
    if !o.contains("multiline") && !o.contains("null-data") {
        if o.contains("crlf") {
            let cr = str.find(text,"\\r")
            if cr>=0 && (cr==0 || str.byte_at(text,cr-1)!=92) { argv.fault("regex: the literal \"\\r\" is not allowed in a pattern (bytes "+str.from_i64(cr)+".."+str.from_i64(cr+1)+")") }
        }
        var i = str.find(text,"\\n")
        if i<0 { i = str.find(text,"\n") }
        if i>=0 && (i==0 || str.byte_at(text,i-1)!=92) { argv.fault("regex: the literal \"\\n\" is not allowed in a pattern (bytes "+str.from_i64(i)+".."+str.from_i64(i+1)+")") }
    }
    if o.contains("line-regexp") { text = "^(?:"+text+")$" }
    if o.contains("null-data") { o.remove("multiline") }
    var flags = ""
    if o.contains("word-regexp") { flags += "w" }
    if o.get("engine")=="pcre2" || (o.get("engine")=="auto" && needs_pcre(text)) { flags += "p" }
    if o.contains("no-unicode") { flags += "b" }
    if o.contains("multiline") { flags += "m"; if o.contains("multiline-dotall") { flags += "s" } }
    if o.contains("crlf") { flags += "Rm" }
    if o.get("case")=="ignore-case" || (o.get("case")=="smart-case" && !upper) { flags += "i" }
    if pats.len()>1 && !o.contains("fixed-strings") {
        for i in 0..pats.len() {
            let sub = regex.compile(Bytes.from_str(pats.get(i)),flags)
            if sub[3]!=0 { argv.fault("regex: "+regex.error(sub)+" (bytes "+str.from_i64(sub[4])+".."+str.from_i64(sub[5])+")") }
        }
    }
    var r = regex.compile(Bytes.from_str(text),flags)
    if o.contains("multiline") && r[3]==0 && regex.line_safe(r,o.contains("crlf")) { o.remove("multiline") }
    r[16] = 1
    if r[17]==0 && !o.contains("word-regexp") { r[14] = 1 }
    if r[3]!=0 { argv.fault("regex: "+regex.error(r)+" (bytes "+str.from_i64(r[4])+".."+str.from_i64(r[5])+")") }
    if !o.contains("multiline") { regex.prepare(r,o.get("mode")=="count" && !o.contains("only-matching")) }
    r
}
