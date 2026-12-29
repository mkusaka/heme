use regex
use compile
use literal
use pivot
use runs
use tagged

fn push_engine_repl(mut out: Bytes,tpl: Bytes,parts: Vec[i64],t: Bytes,cap: Vec[i64]) {
    var i=0
    while i<parts.len() {
        if parts[i]>=0 { regex.append(mut out,tpl,parts[i],parts[i+1]) }
        else {
            let k=2*parts[i+1]
            if cap[k]>=0 { regex.append(mut out,t,cap[k],cap[k+1]) }
        }
        i+=2
    }
}
// Preview records both source and output byte ranges per match.
pub fn replace_bytes_scratch(o: Vec[i64], r: Vec[i64], p: Bytes, tpl: Bytes, parts: Vec[i64], t: Bytes, mut out: Bytes, mut spans: Vec[i64]) -> i64 {
    if compile.literal(p,o) { return literal.replace_fixed(o,p,tpl,parts,t,mut out,mut spans) }
    let a=pivot.run(r,r[8])
    if a!=0 && o[2]==0 && parts.len()==2 && parts[0]>=0 && parts[1]==parts[0]+1 {
        let l=r[a+1]; let h=r[a+2]; let c=tpl[parts[0]]
        if (l>10 || h<10) && c!=10 { return runs.replace(t,l,h,c,o[1]!=0,mut out,mut spans) }
    }
    var lead=Bytes.new(); var sep=Bytes.new(); var spec: Vec[i64]=Vec.new()
    if pivot.plan(r,mut lead,mut sep,mut spec) {
        return pivot.replace(o,t,tpl,parts,lead,sep,spec,mut out,mut spans)
    }
    var groups=false
    for j in 0..parts.len()/2 { if parts[2*j]<0 && parts[2*j+1]!=0 { groups=true } }
    var at=0; var prev=0; var count=0
    var slots=2
    if groups { slots+=2*r[2] }
    var cap: Vec[i64]=Vec.with_capacity(slots)
    var regs: Vec[i64]=Vec.zeroed(slots)
    var seen: Vec[i64]=Vec.zeroed((r.len()-r[15])/6)
    var q: Vec[i64]=Vec.new(); var next: Vec[i64]=Vec.new()
    if t.len()<r[17] { return -1 }
    var width=slots; if slots>62 { width=2 }
    var longest= !groups && r[16]==0 && r[25]==0
    if longest && r[18]!=0 {
        for j in 0..t.len() { if t[j]>=128 { longest=false; break } }
    }
    var guards: Vec[i64]=Vec.new()
    for j in 0..seen.len() {
        let pc=r[15]+6*j
        if r[pc]==24 { guards.push(r[pc+1]) }
    }
    var states: Vec[i64]=Vec.new(); states.push(0); states.push(0)
    var code: Vec[i64]=Vec.new(); code.push(0)
    var index: Vec[i64]=Vec.zeroed(4096+256)
    var stamps: Vec[i64]=Vec.zeroed(r.len()-r[15])
    var dest: Vec[i64]=Vec.new()
    var rows: Vec[i64]=Vec.zeroed(2*width*(r.len()-r[15]))
    while at<=t.len() && (o[2]==0 || count<o[2]) {
        tagged.find(r,t,at,width,longest,guards,mut states,mut index,mut code,mut stamps,mut dest,mut rows,mut cap)
        if width<slots && cap.len()!=0 {
            let left=cap[0]; let right=cap[1]
            regex.search_into(r,t,left,t.len(),true,right,mut cap,mut regs,mut seen,mut q,mut next)
        }
        if cap.len()==0 { break }
        let lo=cap[0]; let hi=cap[1]
        if hi!=lo || count==0 || hi!=prev {
            regex.append(mut out,t,prev,lo)
            let start=out.len()
            push_engine_repl(mut out,tpl,parts,t,cap)
            if o[1]!=0 { spans.push(lo); spans.push(hi); spans.push(start); spans.push(out.len()) }
            count+=1; prev=hi
        }
        at=hi
        if lo==hi { if r[14]!=0 { at+=1 } else { at+=regex.width(regex.scalar(t,at,t.len())) } }
    }
    regex.append(mut out,t,prev,t.len()); count
}
