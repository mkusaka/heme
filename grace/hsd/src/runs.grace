use std.simd.{u8x32,u8x16}
use std.bits

// One byte per nonempty ASCII run: the destination never overtakes the
// source. A speculative 16-byte copy fits whenever the source has 16 left;
// later stores overwrite the unused suffix before we expose the result.
fn copy_gap(mut dst: Bytes,w: i64,t: Bytes,start: i64,n: i64) {
    if n<=16 && start+16<=t.len() { u8x16.load(t,start).store(dst,w) }
    else if n>0 { dst.copy_from(w,t,start,n) }
}
// A preview needs only the outer offsets of a consecutive set of changed
// lines. Count line feeds between run starts, not one span per match.
pub fn replace(t: Bytes,l: i64,h: i64,c: i64,view: bool,mut out: Bytes,mut s: Vec[i64]) -> i64 {
    let n=t.len(); out.reserve(n); out.set_len(n)
    var base=0; var prev=0; var w=0; var count=0; var gap=2; var active=false
    var lo=0; var dest=0
    while base<n {
        var mask=0; var lf=0
        if base+32<=n {
            let v=u8x32.load(t,base)
            mask=v.ge(u8x32.splat(l)).bitmask() & v.le(u8x32.splat(h)).bitmask()
            if view { lf=v.eq(u8x32.splat(10)).bitmask() }
        } else {
            for j in base..n {
                if t[j]>=l && t[j]<=h { mask=mask | (1<<(j-base)) }
                if view && t[j]==10 { lf=lf | (1<<(j-base)) }
            }
        }
        var edges=mask ^ ((mask<<1)&4294967295)
        if active { edges=edges ^ 1 }
        while edges!=0 {
            let bit=bits.ctz(edges); let at=base+bit; edges=edges & (edges-1)
            if active { prev=at; active=false; continue }
            if view {
                let before=lf & ((1<<bit)-1); lf=lf ^ before
                if before!=0 { gap+=1; if (before & (before-1))!=0 { gap+=1 } }
                if gap>1 {
                    if count>0 { s.push(lo); s.push(prev); s.push(dest); s.push(w) }
                    lo=at; dest=w+at-prev
                }
                gap=0
            }
            copy_gap(mut out,w,t,prev,at-prev); w+=at-prev
            out[w]=c; w+=1; count+=1; active=true
        }
        if lf!=0 { gap+=1; if (lf & (lf-1))!=0 { gap+=1 } }
        base+=32
    }
    if active { prev=n }
    if view && count>0 { s.push(lo); s.push(prev); s.push(dest); s.push(w) }
    out.copy_from(w,t,prev,n-prev); out.set_len(w+n-prev); count
}
