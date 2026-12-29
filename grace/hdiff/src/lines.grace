use std.simd.{u8x32}
use std.bits
use std.str
use std.sys
use std.fs
pub fn append(mut b:Bytes,d:Bytes,l:i64,r:i64) {
    if r<=l { return }
    let p=b.len()
    b.reserve(r-l)
    b.set_len(p+r-l)
    b.copy_from(p,d,l,r-l)
}
pub fn read_operand(path:str) -> Bytes with fs.Read {
    if path!="-" { return fs.read_bytes(path) }
    var b=Bytes.with_capacity(4096)
    while !sys.stdin_eof() {
        let s=sys.read_stdin_bytes(1)
        if !sys.stdin_eof() { b.push(str.byte_at(s,0)) }
    }
    b
}
pub fn is_binary(d:Bytes) -> bool {
    let p=d.find_byte(0,0)
    p>=0 && p<4096
}
pub fn incomplete(d:Bytes) -> bool { d.len()>0 && d[d.len()-1]!=10 }
pub fn prepare_text(mut d:Bytes,strip:bool,ed:bool) {
    if strip {
        var w=0
        for i in 0..d.len() {
            if d[i]==13 && i+1<d.len() && d[i+1]==10 { continue }
            d[w]=d[i]; w+=1
        }
        d.set_len(w)
    }
    if ed && incomplete(d) { d.push(10) }
}
pub fn split_starts(d:Bytes) -> Vec[i64] {
    var v=Vec[i64].with_capacity(d.len()/20+2)
    v.push(0)
    var i=0
    while i+32<=d.len() {
        var mask=u8x32.load(d,i).eq(u8x32.splat(10)).bitmask()
        while mask!=0 {
            v.push(i+bits.ctz(mask)+1)
            mask=mask&(mask-1)
        }
        i+=32
    }
    while i<d.len() { if d[i]==10 { v.push(i+1) }; i+=1 }
    if d.len()>0 && d[d.len()-1]!=10 { v.push(d.len()) }
    v
}
pub fn white(c:i64) -> bool { c==32 || c==9 || (c>=11 && c<=13) }
// Compare keys lazily: the common path doesn't need either normalized copy.
pub fn matches(a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],i:i64,j:i64,o:Vec[i64]) -> bool {
    var p=s[i]; var q=t[j]; var e=s[i+1]; var f=t[j+1]
    if e-p==f-q && a.slice_eq(p,e-p,b,q) { return true }
    let mode=o[3]; let fold=o[105]>0
    if mode==0 && !fold { return false }
    if mode>0 {
        if a[e-1]==10 { e-=1 }; if b[f-1]==10 { f-=1 }
        while e>p && white(a[e-1]) { e-=1 }
        while f>q && white(b[f-1]) { f-=1 }
    }
    while p<e && q<f {
        if mode>=2 {
            if mode==2 && white(a[p])!=white(b[q]) { return false }
            while p<e && white(a[p]) { p+=1 }
            while q<f && white(b[q]) { q+=1 }
        }
        var x=a[p]; var y=b[q]
        if fold {
            if x>=65 && x<=90 { x+=32 }
            if y>=65 && y<=90 { y+=32 }
        }
        if x!=y { return false }
        p+=1; q+=1
    }
    p==e && q==f
}
pub fn blank(d:Bytes,l:i64,r:i64,mode:i64) -> bool {
    for i in l..r { if d[i]!=10 && (mode==0 || !white(d[i])) { return false } }
    true
}
