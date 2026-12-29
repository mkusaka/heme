use std.fs
use std.sys
use std.time
use std.str
use render
pub fn name(names:StrVec,k:i64,path:str) -> str {
    if names.len()>2+k { return names.get(2+k) }
    path
}
pub fn quote(s:str,label:bool) -> str {
    var need=false
    for i in 0..str.len(s) {
        let c=str.byte_at(s,i)
        if c==10 || c==13 || (!label && (c<=32 || c>=127 || c==34 || c==92)) { need=true; break }
    }
    if !need { return s }
    var b=Bytes.new(); b.push(34)
    for i in 0..str.len(s) {
        let c=str.byte_at(s,i)
        if c>=7 && c<=13 { b.push(92); b.push(str.byte_at("abtnvfr",c-7)) }
        else if c<32 || c>=127 { b.push(92); b.push(48+(c>>6)); b.push(48+((c>>3)&7)); b.push(48+(c&7)) }
        else { if c==34 || c==92 { b.push(92) }; b.push(c) }
    }
    b.push(34); b.slice_str(0,b.len())
}
fn signed(d:Bytes,i:i64) -> i64 {
    let x=d[i]*16777216+d[i+1]*65536+d[i+2]*256+d[i+3]
    if x>=2147483648 { return x-4294967296 }
    x
}
// Read the compatibility transition table of the system TZif file.
fn offset(sec:i64) -> i64 with fs.Read {
    var path="/etc/localtime"
    if sys.has_env("TZ") {
        let zone=sys.env("TZ")
        if zone=="" || str.contains(zone,"..") { return 0 }
        path="/usr/share/zoneinfo/"+zone
    }
    let d=fs.read_bytes(path)
    if d.len()<50 || !d.slice_eq_str(0,4,"TZif") { return 0 }
    let n=signed(d,32)
    if n<0 || 50+5*n>d.len() { return 0 }
    var id=0
    for i in 0..n { if signed(d,44+4*i)>sec { break }; id=d[44+4*n+i] }
    let p=44+5*n+6*id
    if p+4>d.len() { return 0 }
    signed(d,p)
}
fn two(x:i64) -> str { if x<10 { return "0"+str.from_i64(x) }; str.from_i64(x) }
fn timestamp(path:str,context:bool) -> str with fs.Read {
    var sec=fs.mtime_sec(path)
    if path=="-" { sec=time.unix_sec() }
    let zone=offset(sec)
    if context {
        let s=time.format_http_date(sec+zone)
        var day=str.slice(s,5,7)
        if str.byte_at(day,0)==48 { day=" "+str.slice(day,1,2) }
        return str.slice(s,0,3)+" "+str.slice(s,8,11)+" "+day+" "+str.slice(s,17,25)+" "+str.slice(s,12,16)
    }
    let iso=time.format_iso8601(sec+zone)
    var sign="+"; var m=zone/60
    if m<0 { sign="-"; m= -m }
    str.slice(iso,0,10)+" "+str.slice(iso,11,19)+".000000000 "+sign+two(m/60)+two(m%60)
}
fn title_text(names:StrVec,k:i64,path:str,ctx:bool) -> str with fs.Read {
    if names.len()>k+2 { return quote(names.get(k+2),true) }
    quote(path,false)+"\t"+timestamp(path,ctx)
}
pub fn preamble(mut out:Bytes,x:str,y:str,names:StrVec,o:Vec[i64],child:bool) with fs.Read {
    if child { out.push_str("diff"+names.get(0)+" "+quote(name(names,0,x),false)+" "+quote(name(names,1,y),false)+"\n") }
    if o[99]+o[117]==0 { return }
    let ctx=o[99]>0
    var p="--- "; var q="+++ "
    if ctx { p="*** "; q="--- " }
    render.header(mut out,p+title_text(names,0,x,ctx),o[155])
    render.header(mut out,q+title_text(names,1,y,ctx),o[155])
}
