use std.str
use std.simd.{u8x32}
use std.bits
use regex
use cli_text
fn line_start_min(d: Bytes, pos: i64, floor: i64) -> i64 {
    var i=pos
    while i>=floor+32 {
        let mask=u8x32.load(d,i-32).eq(u8x32.splat(10)).bitmask()
        if mask!=0 { return i-(bits.clz(mask)-32) }
        i-=32
    }
    while i>floor && d[i-1]!=10 { i-=1 }; i
}
fn line_end_after(d: Bytes, pos: i64) -> i64 {
    let j=d.find_byte(10,pos); if j<0 { return d.len() }; j+1
}
fn span_line_end(d: Bytes,s: Vec[i64],i: i64) -> i64 {
    let h=s[i+1]; if h>s[i] && d[h-1]==10 { return h }; line_end_after(d,h)
}
fn back(d: Bytes, pos: i64, floor: i64) -> i64 {
    var i=pos; for j in 0..2 { if i>floor { i=line_start_min(d,i-1,floor) } }; i
}
fn emit_lines(mut b: Bytes,d: Bytes,l: i64,h: i64,c: i64) -> i64 {
    var i=l; var n=0
    while i<h {
        var j=line_end_after(d,i); if j>h { j=h }
        b.push(c); regex.append(mut b,d,i,j)
        if d[j-1]!=10 { b.push_str("\n\\ No newline at end of file\n") }
        i=j; n+=1
    }
    n
}
fn number(mut out: Bytes,n: i64) {
    if n>=10 { number(mut out,n/10) }
    out.push(48+n%10)
}
fn header(mut out: Bytes,base: i64,count: i64) {
    var n=base; if count==0 { n-=1 }
    number(mut out,n); out.push(44); number(mut out,count)
}
fn lines(d: Bytes,start: i64,end: i64) -> i64 {
    var x=start; var n=0
    while x+32<=end {
        n+=u8x32.load(d,x).eq(u8x32.splat(10)).count_ones(); x+=32
    }
    while x<end { if d[x]==10 { n+=1 }; x+=1 }
    n
}
// A single change covering all lines needs no temporary hunk. Compute the
// exact header and insert the prefixes into one pre-sized destination.
fn whole(mut out: Bytes,d: Bytes,c: i64,n: i64) {
    let start=out.len(); out.set_len(start+d.len()+n)
    var w=start; var p=0; var i=0
    while i+32<=d.len() {
        var mask=u8x32.load(d,i).eq(u8x32.splat(10)).bitmask()
        while mask!=0 {
            let end=i+bits.ctz(mask)+1; mask=mask & (mask-1)
            out[w]=c; out.copy_from(w+1,d,p,end-p); w+=end-p+1; p=end
        }
        i+=32
    }
    while p<d.len() {
        let end=d.find_byte(10,p)+1
        out[w]=c; out.copy_from(w+1,d,p,end-p); w+=end-p+1; p=end
    }
}
pub fn append_preview(mut out: Bytes,label: str,d: Bytes,s: Vec[i64],result: Bytes) {
    if s.len()==0 { return }
    out.push_str("--- "+label+"\n+++ "+label+"\n")
    if s.len()==4 && d.len()>0 && d[d.len()-1]==10 && result.len()>0 && result[result.len()-1]==10 && line_start_min(d,s[0],0)==0 && span_line_end(d,s,0)==d.len() {
        let old=d.count_byte(10); let newcnt=result.count_byte(10)
        out.reserve(d.len()+result.len()+old+newcnt+64)
        out.push_str("@@ -"); header(mut out,1,old); out.push_str(" +")
        header(mut out,1,newcnt); out.push_str(" @@\n")
        whole(mut out,d,45,old); whole(mut out,result,43,newcnt); return
    }
    var body=Bytes.new(); var line=1; var delta=0; var counted=0; var floor=0; var idx=0
    while idx<s.len() {
        let first=line_start_min(d,s[idx],floor); let low=back(d,first,floor)
        line+=lines(d,counted,low); counted=low
        body.clear(); var old=0; var newcnt=0; var cursor=low; var high=low; var j=idx
        while j<s.len() {
            var l=first
            if j>idx {
                if s[j]>high { l=line_start_min(d,s[j],high); if back(d,l,high)>high { break } }
                else { l=line_start_min(d,s[j],cursor) }
            }
            let ctx=emit_lines(mut body,d,cursor,l,32); old+=ctx; newcnt+=ctx
            var h=span_line_end(d,s,j); let a=s[j+2]-(s[j]-l); var z=a
            while true {
                while j<s.len() {
                    if s[j]>h && line_start_min(d,s[j],h)>h { break }
                    if s[j+1]>h || (s[j]==h && s[j+1]==h && h<d.len() && h>0 && d[h-1]==10) { h=span_line_end(d,s,j) }
                    j+=4
                }
                z=s[j-1]+h-s[j-3]
                if h==d.len() || z==a || result[z-1]==10 { break }
                h=line_end_after(d,h)
            }
            old+=emit_lines(mut body,d,l,h,45); newcnt+=emit_lines(mut body,result,a,z,43)
            cursor=h; high=line_end_after(d,line_end_after(d,h))
        }
        let tail=emit_lines(mut body,d,cursor,high,32); old+=tail; newcnt+=tail
        out.push_str("@@ -"); header(mut out,line,old); out.push_str(" +")
        header(mut out,line+delta,newcnt); out.push_str(" @@\n")
        regex.append(mut out,body,0,body.len()); delta+=newcnt-old; floor=high; idx=j
    }
}
fn push_json_bytes(mut out: Bytes,b: Bytes) {
    out.push(34); var i=0; var start=0; var validated=false; var tested=false
    while i<b.len() {
        if i+32<=b.len() {
            let v=u8x32.load(b,i)
            let a=v.eq(u8x32.splat(34)).select(u8x32.zero(),v)
            let plain=v.eq(u8x32.splat(92)).select(u8x32.zero(),a)
            var mask=0
            if validated { mask=plain.lt(u8x32.splat(32)).bitmask() }
            else { mask=plain.lt(u8x32.splat(32)).select(u8x32.splat(255),plain).movemask() }
            if mask==0 { i+=32; continue }
            i+=bits.ctz(mask)
        }
        let c=b[i]
        if c>=128 && !tested {
            // Grace strings stop at NUL. Validate the remaining bytes once
            // only if the runtime validator will see the complete suffix.
            tested=true
            if b.len()-i>=256 && b.find_byte(0,i)<0 { validated=str.is_valid_utf8(b.slice_str(i,b.len()-i)) }
        }
        if c>=32 && (c<128 || validated) && c!=34 && c!=92 { i+=1; continue }
        regex.append(mut out,b,start,i)
        if c==34 || c==92 { out.push(92); out.push(c) }
        else if c==10 { out.push(92); out.push(110) } else if c==13 { out.push_str("\\r") } else if c==9 { out.push_str("\\t") }
        else if c==8 { out.push_str("\\b") } else if c==12 { out.push_str("\\f") }
        else if c<32 { out.push_str("\\u00"+cli_text.hex(c)) }
        else {
            let cp=regex.scalar(b,i,b.len())
            if cp<0 { out.push_str("\\ufffd") } else { let w=regex.width(cp); regex.append(mut out,b,i,i+w); i+=w-1 }
        }
        i+=1; start=i
    }
    regex.append(mut out,b,start,b.len()); out.push(34)
}
pub fn format_json(st: Vec[i64],with_preview: bool,b: Bytes) -> Bytes {
    var out=Bytes.with_capacity(b.len()+b.len()/16+96)
    out.push_str("{\"files_scanned\":"+str.from_i64(st[0])+",\"files_changed\":"+str.from_i64(st[1])+",\"replacements\":"+str.from_i64(st[2]))
    if with_preview { out.push_str(",\"preview\":"); push_json_bytes(mut out,b) }
    out.push_str("}\n"); out
}
