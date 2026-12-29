use std.simd.{u8x32}
use std.bits
use regex

// Read only the simple, case-sensitive subset of the compiled AST. A zero
// node is never a range; leave all other forms to the ordered VM.
fn ascii(r: Vec[i64],n: i64) -> bool {
    n!=0 && r[n]==1 && r[n+2]<128 && (r[n+5]&1)==0
}
fn single(r: Vec[i64],n: i64) -> bool { ascii(r,n) && r[n+1]==r[n+2] }
pub fn run(r: Vec[i64],n: i64) -> i64 {
    if n==0 || r[n]!=13 || r[n+2]!=1 || r[n+3]!=-1 || r[n+4]!=0 { return 0 }
    let a=r[n+1]; if ascii(r,a) { return a }; 0
}
fn group(r: Vec[i64],n: i64,id: i64) -> i64 {
    if n==0 || r[n]!=14 || r[n+2]!=id { return 0 }
    run(r,r[n+1])
}
fn inside(x: i64,l: i64,h: i64) -> bool { x>=l && x<=h }
fn identity(parts: Vec[i64],tpl: Bytes,sep: Bytes,tail: i64) -> bool {
    if parts.len()==2 && parts[0]<0 && parts[1]==0 { return true }
    if tail>=0 {
        if parts.len()!=8 || parts[6]>=0 || parts[7]!=3 { return false }
    } else if parts.len()!=6 { return false }
    parts[0]<0 && parts[1]==1 && parts[2]>=0 && parts[3]-parts[2]==sep.len() && tpl.slice_eq(parts[2],sep.len(),sep,0) && parts[4]<0 && parts[5]==2
}
// Each separator ends outside the first run, with any preceding separator
// bytes inside it. This fixes the greedy split even for a suffix of the run.
pub fn plan(r: Vec[i64],mut lead: Bytes,mut sep: Bytes,mut spec: Vec[i64]) -> bool {
    if r[2]<2 || r[2]>3 { return false }
    var n=r[8]; var rev: Vec[i64]=Vec.new()
    while n!=0 && r[n]==11 { rev.push(r[n+2]); n=r[n+1] }
    rev.push(n)
    var i=0; var tail = -1; var multi=0
    if r[2]==3 {
        let g=rev[0]; if r[g]!=14 || r[g+2]!=3 { return false }
        let alt=r[g+1]; if alt==0 || r[alt]!=12 { return false }
        let x=r[alt+1]; let y=r[alt+2]
        if !single(r,x) || y==0 || r[y]!=10 || r[y+1]!=36 || (r[y+5]&64)!=0 { return false }
        multi=r[y+5]&2
        tail=r[x+1]; i+=1
    }
    if rev.len()<i+3 { return false }
    let b=group(r,rev[i],2); if b==0 { return false }; i+=1
    let end=i
    while i<rev.len() && single(r,rev[i]) { i+=1 }
    if i==end || i==rev.len() { return false }
    let a=group(r,rev[i],1); if a==0 { return false }
    let l=r[a+1]; let h=r[a+2]
    var j=i
    while j>end {
        j-=1; let x=r[rev[j]+1]
        if inside(x,l,h)!=(j>end) { return false }; sep.push(x)
    }
    j=rev.len()
    while j>i+1 {
        j-=1; if !single(r,rev[j]) { return false }; lead.push(r[rev[j]+1])
    }
    // A prefix ending inside the run would require testing multiple splits.
    if lead.len()>0 && inside(lead[lead.len()-1],l,h) { return false }
    if tail>=0 && inside(tail,r[b+1],r[b+2]) { return false }
    spec.push(l); spec.push(h); spec.push(r[b+1]); spec.push(r[b+2]); spec.push(tail); spec.push(multi); true
}
fn emit(mut out: Bytes,t: Bytes,tpl: Bytes,parts: Vec[i64],cap: Vec[i64]) {
    var j=0
    while j<parts.len() {
        if parts[j]>=0 { regex.append(mut out,tpl,parts[j],parts[j+1]) }
        else { let k=parts[j+1]*2; regex.append(mut out,t,cap[k],cap[k+1]) }
        j+=2
    }
}
// For disjoint alphabets an identity edit has no ambiguous overlap:
// only the neighbours of a one-byte separator matter. A trailing assertion
// still needs the end of the right run, never the start of the left one.
fn count_pairs(t: Bytes,l: i64,h: i64,low: i64,high: i64,pivot: i64,tail: i64,multi: bool) -> i64 {
    var i=1; var total=0
    while i+32<t.len() {
        let left=u8x32.load(t,i-1); let right=u8x32.load(t,i+1)
        let a=left.ge(u8x32.splat(l)).select(left,u8x32.splat(255))
        let b=right.ge(u8x32.splat(low)).select(right,u8x32.splat(255))
        let mid=u8x32.load(t,i).eq(u8x32.splat(pivot)).select(a,u8x32.splat(255))
        let valid=mid.le(u8x32.splat(h)).select(b,u8x32.splat(255)).le(u8x32.splat(high))
        if tail<0 { total+=valid.count_ones() } else {
            var mask=valid.bitmask()
            while mask!=0 {
                var z=i+bits.ctz(mask)+2; mask=mask & (mask-1)
                while z<t.len() && inside(t[z],low,high) { z+=1 }
                if z==t.len() || t[z]==tail || (multi && t[z]==10) { total+=1 }
            }
        }
        i+=32
    }
    while i+1<t.len() {
        if t[i]==pivot && inside(t[i-1],l,h) && inside(t[i+1],low,high) {
            var z=i+2
            while z<t.len() && inside(t[z],low,high) { z+=1 }
            if tail<0 || z==t.len() || t[z]==tail || (multi && t[z]==10) { total+=1 }
        }
        i+=1
    }
    total
}
pub fn replace(o: Vec[i64],t: Bytes,tpl: Bytes,parts: Vec[i64],lead: Bytes,sep: Bytes,spec: Vec[i64],mut out: Bytes,mut spans: Vec[i64]) -> i64 {
    let l=spec[0]; let h=spec[1]; let low=spec[2]; let high=spec[3]; let tail=spec[4]
    let multi=spec[5]!=0
    let same=o[1]==0 && lead.len()==0 && identity(parts,tpl,sep,tail)
    let k=sep.len(); let m=lead.len(); let pivot=sep[k-1]
    if same && k==1 && o[2]==0 && (h<low || high<l) && !inside(pivot,low,high) && !inside(tail,l,h) {
        return -1-count_pairs(t,l,h,low,high,pivot,tail,multi)
    }
    let needle=u8x32.splat(pivot); let before=u8x32.splat(sep[0])
    var cap: Vec[i64]=Vec.zeroed(8)
    var base=k+m; var prev=0; var count=0
    while base<t.len()-1 && (o[2]==0 || count<o[2]) {
        var mask=1; var step=1
        if base+32<t.len() {
            // Even for k=1 keep the two predicates together. Branching
            // between them makes the ARM backend spill all 32 mask lanes.
            mask=u8x32.load(t,base).eq(needle).bitmask() & u8x32.load(t,base+1-k).eq(before).bitmask()
            step=32
        }
        while mask!=0 {
            let p=base+bits.ctz(mask); mask=mask & (mask-1)
            let split=p+1-k
            if split<=prev+m || t[p]!=pivot || !inside(t[p+1],low,high) || !inside(t[split-1],l,h) { continue }
            if k>1 && !t.slice_eq(split,k,sep,0) { continue }
            var a=split-1
            while a>prev+m && inside(t[a-1],l,h) { a-=1 }
            let lo=a-m
            if m>0 && !t.slice_eq(lo,m,lead,0) { continue }
            var z=p+2
            while z<t.len() && inside(t[z],low,high) { z+=1 }
            var hi=z
            if tail>=0 && z<t.len() {
                if t[z]==tail { hi+=1 } else if !multi || t[z]!=10 { continue }
            }
            if !same {
                cap[0]=lo; cap[1]=hi; cap[2]=a; cap[3]=split; cap[4]=p+1; cap[5]=z; cap[6]=z; cap[7]=hi
                regex.append(mut out,t,prev,lo); let start=out.len()
                emit(mut out,t,tpl,parts,cap)
                if o[1]!=0 { spans.push(lo); spans.push(hi); spans.push(start); spans.push(out.len()) }
            }
            prev=hi; count+=1
            if o[2]!=0 && count>=o[2] { break }
        }
        base+=step
    }
    if same || count==0 { return -count-1 }
    regex.append(mut out,t,prev,t.len()); count
}
