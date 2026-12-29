// DIRC v2/v3 padded names, v4 prefix compression, extensions and trailer.
use std.str
use std.crypto
const MASK: i64 = 4294967295
fn be(b: Bytes,i: i64) -> i64 { (b[i]<<24)|(b[i+1]<<16)|(b[i+2]<<8)|b[i+3] }
fn rot(x: i64,k: i64) -> i64 { ((x<<k)|(x>>(32-k)))&MASK }
// Git's legacy checksum. The standard library supplies only SHA-256.
pub fn sha1(data: Bytes,n: i64) -> Bytes {
    let len = ((n+72)/64)*64
    var b = Bytes.zeroed(len)
    b.copy_from(0,data,0,n); b[n] = 128
    for i in 0..8 { b[len-1-i] = ((n*8)>>(i*8))&255 }
    var h: Vec[i64] = Vec.new()
    h.push(0x67452301); h.push(0xefcdab89); h.push(0x98badcfe); h.push(0x10325476); h.push(0xc3d2e1f0)
    var w: Vec[i64] = Vec.zeroed(80)
    for block in 0..len/64 {
        for i in 0..16 { w[i] = be(b,block*64+i*4) }
        for i in 16..80 { w[i] = rot(w[i-3]^w[i-8]^w[i-14]^w[i-16],1) }
        var a = h[0]; var x = h[1]; var c = h[2]; var d = h[3]; var e = h[4]
        for i in 0..80 {
            var f = x^c^d; var k = 0xca62c1d6
            if i<20 { f = (x&c)|((~x)&d); k = 0x5a827999 }
            else if i<40 { k = 0x6ed9eba1 }
            else if i<60 { f = (x&c)|(x&d)|(c&d); k = 0x8f1bbcdc }
            let tmp = (rot(a,5)+f+e+k+w[i])&MASK
            e = d; d = c; c = rot(x,30); x = a; a = tmp
        }
        h[0] = (h[0]+a)&MASK; h[1] = (h[1]+x)&MASK; h[2] = (h[2]+c)&MASK
        h[3] = (h[3]+d)&MASK; h[4] = (h[4]+e)&MASK
    }
    var out = Bytes.with_capacity(20)
    for x in h { for i in 0..4 { out.push((x>>(24-i*8))&255) } }
    out
}
fn checksum(data: Bytes,width: i64) -> i64 {
    let n = data.len()-width
    if width==32 {
        var prefix = Bytes.zeroed(n); prefix.copy_from(0,data,0,n)
        let digest = crypto.sha256_raw(prefix)
        for i in 0..32 { if data[n+i]!=digest[i] { return n+i } }
    } else {
        let digest = sha1(data,n)
        for i in 0..20 { if data[n+i]!=digest[i] { return n+i } }
    }
    -1
}
fn err(why: str,pos: i64) -> str { "the git index "+why+" (at byte "+str.from_i64(pos)+")" }
pub fn safe(path: str) -> bool {
    let parts = str.split(path,"/")
    for i in 0..parts.len() {
        let p = parts.get(i)
        if p=="" || p=="." || p==".." || str.to_lower(p)==".git" { return false }
    }
    path!="" && !str.starts_with(path,"/") && !str.ends_with(path,"/")
}
pub fn parse(b: Bytes,mut paths: StrVec,mut modes: Vec[i64]) -> str {
    if b.len()<12 { return err("ends early",b.len()) }
    if b.slice_str(0,4)!="DIRC" { return "the git index is not a DIRC index" }
    let version = be(b,4)
    if version<2 || version>4 { return "the git index version "+str.from_i64(version)+" is not supported (2 through 4)" }
    if b.len()<32 { return err("ends early",b.len()) }
    let count = be(b,8)
    var width = 20
    if b.len()>=44 && checksum(b,32)<0 { width = 32 }
    let limit = b.len()-width; let header = 42+width
    if count*(header+1)>limit-12 { return err("is truncated",12) }
    var pos = 12; var prev = ""
    for i in 0..count {
        let start = pos
        if pos+header>=limit { return err("is truncated",start) }
        let mode = be(b,pos+24)
        pos += header
        let flags = b[pos-2]*256+b[pos-1]
        if (flags&16384)!=0 {
            if version==2 { return err("holds a malformed entry",start) }
            if pos+2>=limit { return err("is truncated",start) }
            pos += 2
        }
        var prefix = ""
        if version==4 {
            var drop = b[pos]&127
            while (b[pos]&128)!=0 {
                pos += 1
                if pos>=limit || drop>str.len(prev) { return err("holds a malformed entry",start) }
                drop = ((drop+1)<<7)|(b[pos]&127)
            }
            pos += 1
            if drop>str.len(prev) { return err("holds a malformed entry",start) }
            prefix = str.slice(prev,0,str.len(prev)-drop)
        }
        let end = b.find_byte(0,pos)
        if end<0 || end>=limit { return err("is truncated",start) }
        let path = prefix+b.slice_str(pos,end-pos)
        var hint = str.len(path); if hint>4095 { hint = 4095 }
        if hint!=(flags&4095) || !safe(path) { return err("holds a malformed path",start) }
        pos = end+1
        if version<4 { pos = start+((pos-start+7)/8)*8 }
        if pos>limit { return err("is truncated",start) }
        paths.push(path); modes.push(mode); prev = path
    }
    let ext = pos; var refused = -1
    while pos<limit {
        if pos+8>limit { return err("holds a malformed extension",ext) }
        let len = be(b,pos+4)
        if pos+8+len>limit { return err("holds a malformed extension",ext) }
        if refused<0 && (b[pos]<65 || b[pos]>90) { refused = be(b,pos) }
        pos += 8+len
    }
    if width==20 {
        let bad = checksum(b,width)
        if bad>=0 { return err("checksum does not match",bad) }
    }
    if refused>=0 { return "the git index needs a split or sparse-directory extension (signature "+str.from_i64(refused)+")" }
    ""
}
