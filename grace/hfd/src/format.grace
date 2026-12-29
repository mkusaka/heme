use std.str
use std.collections.{Dict}
use argv

pub fn generate(fmt: str,path: str,sep: str) -> str {
    let start = str.rfind(path,"/")+1
    let leaf = str.slice(path,start,str.len(path))
    var parent = "."
    if start==1 { parent = "/" }
    if start>1 { parent = str.slice(path,0,start-1) }
    var end = str.rfind(path,".")
    if end<=start { end = str.len(path) }
    var stem = str.slice(path,start,end)
    var fullstem = str.strip_prefix(str.slice(path,0,end),"./")
    if stem=="." {
        stem = ""; fullstem = str.strip_prefix(parent,"./")
        if fullstem=="." { fullstem = "" }
    }
    var out = Bytes.with_capacity(str.len(fmt)+str.len(path))
    var i = 0
    while i<str.len(fmt) {
        let b = str.byte_at(fmt,i); i += 1
        if (b==123 || b==125) && i<str.len(fmt) && str.byte_at(fmt,i)==b { out.push(b); i += 1; continue }
        if b==123 {
            let s = str.slice(fmt,i,str.len(fmt))
            let close = str.find(s,"}")
            if close>=0 && close<=2 && close+1<str.len(s) && str.byte_at(s,close+1)==125 {
                out.push(123); out.push_str(str.slice(s,0,close+1)); i += close+2; continue
            }
            if str.starts_with(s,"}") { out.push_str(str.replace_all(path,"/",sep)); i += 1; continue }
            if str.starts_with(s,"/}") { out.push_str(leaf); i += 2; continue }
            if str.starts_with(s,"//}") { out.push_str(str.replace_all(parent,"/",sep)); i += 3; continue }
            if str.starts_with(s,".}") { out.push_str(str.replace_all(fullstem,"/",sep)); i += 2; continue }
            if str.starts_with(s,"/.}") { out.push_str(stem); i += 3; continue }
        }
        out.push(b)
    }
    out.to_str()
}
fn hyperlink(mut out: Bytes,abs: str) {
    out.push(27); out.push_str("]8;;file://")
    let hex = "0123456789ABCDEF"
    for i in 0..str.len(abs) {
        let b = str.byte_at(abs,i)
        if (b>=48 && b<=57) || ((b|32)>=97 && (b|32)<=122) || str.contains("/:-._~",str.slice(abs,i,i+1)) { out.push(b) }
        else { out.push(37); out.push(str.byte_at(hex,b>>4)); out.push(str.byte_at(hex,b&15)) }
    }
    out.push(27); out.push(92)
}
pub fn record(o: Dict,path: str,abs: str,dir: bool,subject: str,span: Vec[i64],mut out: Bytes) {
    let sep = o.get_or("path-separator","/")
    let link = o.get("hyperlink")=="always" || (o.get("hyperlink")=="auto" && argv.on(o,"paint"))
    if link { hyperlink(mut out,abs) }
    if o.contains("format") { out.push_str(generate(o.get("format"),path,sep)) }
    else {
        let offset = str.len(path)-str.len(subject)
        let lo = span[0]+offset; let hi = span[1]+offset
        // The synthetic ./ is not part of the absolute match subject.
        var skip = 0
        if str.starts_with(path,"./") { skip = 2 }
        if argv.on(o,"paint") && hi>lo && lo>=skip && hi<=str.len(path) {
            out.push_str(str.replace_all(str.slice(path,0,lo),"/",sep))
            out.push(27); out.push_str("[1;32m"); out.push_str(str.replace_all(str.slice(path,lo,hi),"/",sep))
            out.push(27); out.push_str("[0m"); out.push_str(str.replace_all(str.slice(path,hi,str.len(path)),"/",sep))
        } else if sep=="/" { out.push_str(path) } else { out.push_str(str.replace_all(path,"/",sep)) }
        if dir { out.push_str(sep) }
    }
    if link { out.push(27); out.push_str("]8;;"); out.push(27); out.push(92) }
    if argv.on(o,"print0") { out.push(0) } else { out.push(10) }
}
