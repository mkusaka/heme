use std.str
use utf
use output
use argv

pub fn parse_encoding_mode(value: str) -> i64 {
    let s = str.to_lower(value)
    if s=="auto" { return 0 }
    if s=="none" { return 1 }
    if s=="utf-8" || s=="utf8" { return 2 }
    if s=="utf-16" || s=="utf16" || s=="utf16le" || s=="utf-16le" { return 3 }
    if s=="utf16be" || s=="utf-16be" { return 4 }
    if s!="" && !str.contains(s," ") && str.contains(" latin1 latin-1 iso-8859-1 iso_8859_1 l1 iso-ir-100 cp819 ibm819 windows-1252 cp1252 win1252 x-cp1252 ascii us-ascii ansi_x3.4-1968 "," "+s+" ") { return 5 }
    argv.fault("error parsing flag -E: unknown encoding '"+value+"'")
    -1
}
fn cp1252(x: i64) -> i64 {
    match x {
        128 => 8364, 130 => 8218, 131 => 402, 132 => 8222, 133 => 8230, 134 => 8224, 135 => 8225,
        136 => 710, 137 => 8240, 138 => 352, 139 => 8249, 140 => 338, 142 => 381,
        145 => 8216, 146 => 8217, 147 => 8220, 148 => 8221, 149 => 8226, 150 => 8211, 151 => 8212,
        152 => 732, 153 => 8482, 154 => 353, 155 => 8250, 156 => 339, 158 => 382, 159 => 376, _ => x
    }
}
fn emit(mut out: Bytes,c: i64) {
    if c<128 { out.push(c); return }
    if c<2048 { out.push(192+(c>>6)) }
    else {
        if c<65536 { out.push(224+(c>>12)) }
        else { out.push(240+(c>>18)); out.push(128+((c>>12)&63)) }
        out.push(128+((c>>6)&63))
    }
    out.push(128+(c&63))
}
fn unit(d: Bytes,i: i64,be: bool) -> i64 {
    if be { return d[i]*256+d[i+1] }
    d[i]+d[i+1]*256
}
pub fn decode(d: Bytes,enc: i64) -> Bytes {
    var out = Bytes.with_capacity(d.len())
    var mode = enc; var i = 0
    if enc!=1 && d.len()>=2 {
        if d[0]==255 && d[1]==254 { mode = 3; i = 2 }
        else if d[0]==254 && d[1]==255 { mode = 4; i = 2 }
        else if d.len()>=3 && d[0]==239 && d[1]==187 && d[2]==191 && enc!=3 && enc!=4 { i = 3 }
    }
    if mode<2 { output.append(out,d,i,d.len()); return out }
    while i<d.len() {
        if mode==5 { emit(out,cp1252(d[i])); i += 1 }
        else if mode==2 {
            let c = utf.decode_utf8_unit(d,i,d.len())
            if c<=1114111 { emit(out,c); i += utf.width(c) }
            else {
                let lead = d[i]; i += 1
                if lead>=194 && lead<=244 && i<d.len() {
                    let y = d[i]
                    if !(lead==224 && y<160 || lead==237 && y>=160 || lead==240 && y<144 || lead==244 && y>=144) {
                        while i<d.len() && (d[i]&192)==128 { i += 1 }
                    }
                }
                emit(out,65533)
            }
        } else {
            if i+1>=d.len() { emit(out,65533); break }
            var c = unit(d,i,mode==4); i += 2
            if c>=55296 && c<=57343 {
                var next = 0
                if i+1<d.len() { next = unit(d,i,mode==4) }
                if c<56320 && next>=56320 && next<=57343 { c = 65536+(c-55296)*1024+next-56320; i += 2 }
                else { c = 65533 }
            }
            emit(out,c)
        }
    }
    out
}
