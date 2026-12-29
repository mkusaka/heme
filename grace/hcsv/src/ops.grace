use std.str
use std.collections.{StrMap}
use argv
use csv

pub fn in_window(idx: i64,start: i64,len: i64) -> bool { idx >= start && idx-start < len }
fn resolve_selector(spec: str,raw: str,quoted: bool,count: i64,allow: bool,hdr: StrMap) -> i64 {
    var name = raw
    if !quoted {
        var a = 0
        var z = str.len(raw)
        while a < z && str.byte_at(raw,a) == 32 { a += 1 }
        while z > a && str.byte_at(raw,z-1) == 32 { z -= 1 }
        if a > 0 || z < str.len(raw) {
            let hit = hdr.get_or(raw,-1)
            if hit >= 0 { return hit }
        }
        if a == z { argv.fault("empty column name in selector '"+csv.diag(spec)+"'") }
        name = str.slice(raw,a,z)
        let n = argv.unsigned(name)
        if n != -1 && !str.starts_with(name,"+") {
            if n < 0 { argv.fault("column index '"+name+"' is too large") }
            if n == 0 { argv.fault("column indices are 1-based (got 0)") }
            if n > count {
                var desc = "0 columns"
                if count > 0 { desc = "1..="+str.from_i64(count) }
                var num = str.from_i64(n)
                if n == 9223372036854775807 { num = name }
                argv.fault("column index "+num+" out of range ("+desc+")")
            }
            return n-1
        }
    }
    if !allow { argv.fault("cannot reference column '"+csv.diag(name)+"' by name with --no-headers") }
    let col = hdr.get_or(name,-1)
    if col < 0 { argv.fault("no column named '"+csv.diag(name)+"'") }
    col
}
pub fn resolve_cols(mut cols: Vec[i64],spec: str,b: Bytes,sp: Vec[i64],allow: bool,multi: bool) {
    let count = sp.len()/4
    var hdr = StrMap.new()
    if allow {
        for i in 0..count {
            let a = sp[i*4]
            let size = sp[i*4+1]-a
            let s = b.slice_str(a,size)
            if str.len(s) == size && hdr.get_or(s,-1) < 0 { hdr.insert(s,i) }
        }
    }
    if !multi { cols.push(resolve_selector(spec,spec,false,count,allow,hdr)); return }
    if spec == "" { argv.fault("empty column name in selector ''") }
    var s = Bytes.from_str(spec)
    var o = argv.defaults()
    o[11] = 1
    var fields: Vec[i64] = Vec.new()
    var i = 0
    var line = 1
    csv.scan_row(s,mut i,mut line,o,fields,spec)
    if fields.len() == 0 { argv.fault("unquoted line break in column selector '"+csv.diag(spec)+"' (wrap multiline names in '\"')") }
    for j in 0..fields.len()/4 {
        let k = j*4
        let raw = s.slice_str(fields[k],fields[k+1]-fields[k])
        cols.push(resolve_selector(spec,raw,fields[k+3] == 1,count,allow,hdr))
    }
}
pub fn headers(mut out: Bytes,b: Bytes,sp: Vec[i64]) {
    for i in 0..sp.len()/4 {
        out.push_str(str.from_i64(i+1)); out.push(9)
        csv.escaped(out,b,sp[i*4],sp[i*4+1]); out.push(10)
    }
}
