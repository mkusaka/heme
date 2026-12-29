use regex
use std.simd.{u8x32}
use std.bits

// Flatten $0 once: every literal match has exactly the same bytes.
fn flatten_template(p: Bytes,tpl: Bytes,parts: Vec[i64]) -> Bytes {
    var repl=Bytes.with_capacity(tpl.len())
    var i=0
    while i<parts.len() {
        if parts[i]<0 { regex.append(mut repl,p,0,p.len()) }
        else { regex.append(mut repl,tpl,parts[i],parts[i+1]) }
        i+=2
    }
    repl
}
pub fn replace_fixed(o: Vec[i64],p: Bytes,tpl: Bytes,parts: Vec[i64],t: Bytes,mut out: Bytes,mut spans: Vec[i64]) -> i64 {
    let repl=flatten_template(p,tpl,parts)
    let n=p.len(); let end=t.len()-n+1
    let same=o[1]==0 && n==repl.len() && p.slice_eq(0,n,repl,0)
    let first=u8x32.splat(p[0]); let last=u8x32.splat(p[n-1])
    var base=0; var prev=0; var count=0
    while base<end && (o[2]==0 || count<o[2]) {
        var mask=1; var step=1
        if base+32<=end {
            mask=u8x32.load(t,base).eq(first).bitmask() & u8x32.load(t,base+n-1).eq(last).bitmask()
            step=32
        }
        while mask!=0 {
            let i=base+bits.ctz(mask); mask=mask & (mask-1)
            if i<prev || !t.slice_eq(i,n,p,0) { continue }
            if !same {
                regex.append(mut out,t,prev,i)
                let start=out.len()
                regex.append(mut out,repl,0,repl.len())
                if o[1]!=0 { spans.push(i); spans.push(i+n); spans.push(start); spans.push(out.len()) }
            }
            prev=i+n; count+=1
            if o[2]!=0 && count>=o[2] { break }
        }
        base+=step
    }
    if !same && count>0 { regex.append(mut out,t,prev,t.len()) }
    if same || count==0 { return -count-1 }
    count
}
