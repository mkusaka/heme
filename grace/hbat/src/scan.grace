use std.str
use detect
fn shebang(line: str) -> i64 {
    let words=str.split(str.replace_all(str.trim(str.slice(line,2,str.len(line))),"\t"," ")," ")
    var env=false; var skip=false
    for i in 0..words.len() {
        let s=words.get(i)
        if s=="" { continue }
        if skip { skip=false; continue }
        let base=str.slice(s,str.rfind(s,"/")+1,str.len(s))
        if !env && base=="env" { env=true; continue }
        if env && str.starts_with(s,"-") {
            skip=s=="-u" || s=="-C" || s=="-a" || s=="--unset" || s=="--chdir" || s=="--argv0"
            continue
        }
        if env && str.contains(s,"=") { continue }
        var j=str.len(base)
        while j>0 {
            let ch=str.byte_at(base,j-1)
            if ch!=46 && (ch<48 || ch>57) { break }
            j-=1
        }
        let id=detect.lookup(str.slice(base,0,j),3)
        if id>=0 { return id }
        return 0
    }
    0
}
pub fn detect_lang(name: str,b: Bytes) -> i64 {
    let path=str.replace_all(name,"\\","/")
    let base=str.to_lower(str.slice(path,str.rfind(path,"/")+1,str.len(path)))
    if str.starts_with(base,"dockerfile.") || str.starts_with(base,"containerfile.") { return 18 }
    let special=detect.lookup(base,2)
    if special>=0 { return special }
    let dot=str.rfind(base,".")
    if dot>=0 {
        let ext=detect.lookup(str.slice(base,dot+1,str.len(base)),0)
        if ext>=0 { return ext }
    }
    let nl=b.find_byte(10,0)
    let first=b.slice_str(0,if nl<0 { b.len() } else { nl })
    if str.starts_with(first,"#!") { return shebang(first) }
    let s=str.trim(first)
    if str.starts_with(s,"<?xml") { return 16 }
    let lower=str.to_lower(s)
    if str.starts_with(lower,"<!doctype html") || str.starts_with(lower,"<html") { return 15 }
    if str.starts_with(s,"diff --git ") || str.starts_with(s,"Index: ") || str.starts_with(s,"--- a/") || str.starts_with(s,"--- b/") || str.starts_with(s,"--- /dev/null") || str.starts_with(s,"--- @") { return 19 }
    if str.starts_with(s,"{") || str.starts_with(s,"[") {
        let rest=str.trim(str.slice(s,1,str.len(s)))
        if rest=="" || str.starts_with(rest,"\"") { return 9 }
        if str.starts_with(s,"{") { if str.starts_with(rest,"}") { return 9 } } else {
            if str.contains("{[]-0123456789",str.slice(rest,0,1)) || str.starts_with(rest,"true") || str.starts_with(rest,"false") || str.starts_with(rest,"null") { return 9 }
        }
    }
    0
}
pub fn control(b: Bytes,i: i64) -> bool {
    b[i]==27 || (b[i]==194 && i+1<b.len() && b[i+1]>=128 && b[i+1]<160)
}
fn embedded(x: i64) -> bool { x==127 || (x<32 && x!=24 && x!=26 && x!=27) }
fn scan_ctrl(b: Bytes,start: i64,mut pending: i64,mut dst: Bytes,emit: bool) -> i64 {
    let n=b.len(); var i=start
    if pending==0 {
        let c1=b[i]==194
        i+=1
        while i<n && embedded(b[i]) {
            if emit && b[i]>0 && b[i]<32 { dst.push(b[i]) }
            i+=1
        }
        if i==n { return n }
        let code=if c1 { b[i]-64 } else { b[i] }
        if code==80 || code==88 || code==93 || code==94 || code==95 { pending=code; i+=1 } else {
            var min=48
            if code==91 { i+=1; min=64 } else if c1 { return i+1 }
            while i<n {
                let x=b[i]
                if embedded(x) { if emit && x>0 && x<32 { dst.push(x) } } else if x<32 || x>=min { break }
                i+=1
            }
            if i<n && b[i]>=min && b[i]<=126 { return i+1 }
            if i<n && (b[i]==24 || b[i]==26) { return i+1 }
            return i
        }
    }
    while i<n {
        if b[i]==24 || b[i]==26 || (b[i]==7 && pending==93) { pending=0; return i+1 }
        if control(b,i) {
            pending=0
            if i+1<n && ((b[i]==27 && b[i+1]==92) || (b[i]==194 && b[i+1]==156)) { return i+2 }
            return i
        }
        i+=1
    }
    n
}
pub fn sequence_end(b: Bytes,i: i64) -> i64 {
    var pending=0; var tmp=Bytes.new()
    scan_ctrl(b,i,mut pending,mut tmp,false)
}
pub fn strip_into(b: Bytes,mut pending: i64) -> Bytes {
    var dst=Bytes.with_capacity(b.len()); var i=0
    while i<b.len() {
        if pending!=0 || control(b,i) { i=scan_ctrl(b,i,mut pending,mut dst,true) } else {
            if b[i]==194 && i+1<b.len() && control(b,i+1) { dst.push_str("�") } else { dst.push(b[i]) }
            i+=1
        }
    }
    dst
}
