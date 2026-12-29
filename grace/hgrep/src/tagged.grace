use regex

// In ordinary grep mode LF separates independent subjects. Test anchors
// against those virtual boundaries without copying or slicing each line.
fn boundary(r: Vec[i64],n: i64,t: Bytes,pos: i64,end: i64) -> bool {
    let k = r[n+1]
    if k==65 || k==94 { return pos==0 || t[pos-1]==10 }
    if k==122 || k==36 { return pos==end || t[pos]==10 }
    regex.guard(r,n,t,pos,end)
}

// Ordered subset construction. Each state is [size, closed, pc...]. A closed
// state already has a candidate and may only improve it, never start again.
// A thread in transit through a UTF-8 scalar uses the unused low offsets of
// the six-word instruction as a countdown when byte starts are enabled.
// Edge: state, symbol, assertions, target, accepting source/mask, then one
// source/mask per target pc. Source -1 starts a fresh match at this offset.
fn expand(r: Vec[i64],t: Bytes,pos: i64,x: i64,start: i64,src: i64,tags: i64,longest: bool,mut seen: Vec[i64],mut dest: Vec[i64],mut code: Vec[i64],edge: i64) {
    var pc=start; var mask=tags
    while true {
        let idx=pc-r[15]
        if seen[idx]==edge { return }
        if seen[idx]==0-edge { pc=r[pc+3]; continue }
        seen[idx]=edge
        let delay=idx%6
        if delay!=0 { pc-=1; break }
        let op=r[pc]; let a=r[pc+1]; let b=r[pc+2]
        if op==25 { code[edge+4]=src; code[edge+5]=mask; return }
        if op==21 {
            if pos==t.len() || x==10 { return }
            var c=x; pc=b
            if (r[a+5]&8)==0 { c=t[pos] }
            else if r[14]!=0 { pc+=regex.width(x)-1 }
            if !regex.holds(r,a,c) { return }; break
        }
        if op==22 {
            if r[pc+3]!=0 { seen[idx]=0-edge }
            expand(r,t,pos,x,a,src,mask,longest,mut seen,mut dest,mut code,edge)
            if !longest && code[edge+4]!=-2 { return }
            seen[idx]=edge
        } else if op==23 {
            if a<62 { mask=mask | (1<<a) }
        } else if !boundary(r,a,t,pos,t.len()) { return }
        pc=b
    }
    dest.push(pc); code.push(src); code.push(mask)
}
fn intern(mut states: Vec[i64],dest: Vec[i64],closed: i64) -> i64 {
    let n=dest.len(); var i=0
    while i<states.len() {
        if states[i]==n && states[i+1]==closed {
            var j=0
            while j<n && dest[j]==states[i+2+j] { j+=1 }
            if j==n { return i }
        }
        i+=states[i]+2
    }
    states.push(n); states.push(closed)
    for j in 0..n { states.push(dest[j]) }
    i
}
fn build(r: Vec[i64],t: Bytes,pos: i64,x: i64,key: i64,ctx: i64,s: i64,longest: bool,mut states: Vec[i64],mut seen: Vec[i64],mut dest: Vec[i64],mut code: Vec[i64]) -> i64 {
    let e=code.len(); code.push(s); code.push(key); code.push(ctx); code.push(0); code.push(-2); code.push(0)
    dest.clear(); var closed=states[s+1]
    // A negative pc begins a new start cohort. Longest find keeps the
    // rest of the accepting cohort; ordered find cuts at the first accept.
    var first=false
    for i in 0..states[s] {
        var pc=states[s+2+i]
        if pc<0 {
            if code[e+4]!=-2 { break }
            first=true; pc=0-pc
        }
        let n=dest.len()
        expand(r,t,pos,x,pc,i,0,longest,mut seen,mut dest,mut code,e)
        if first && dest.len()>n { dest[n]=0-dest[n]; first=false }
        if code[e+4]!=-2 { closed=1; if !longest { break } }
    }
    if closed==0 {
        let n=dest.len()
        expand(r,t,pos,x,r[6],-1,0,longest,mut seen,mut dest,mut code,e)
        if longest && dest.len()>n { dest[n]=0-dest[n] }
        if code[e+4]!=-2 { closed=1 }
    }
    let target=intern(mut states,dest,closed)
    code[e+3]=target; e
}
// Bound subset and edge memory. Carry just the current ordered frontier
// across a cache flush; its register rows stay in the same order.
fn reset(s: i64,mut states: Vec[i64],mut index: Vec[i64],mut code: Vec[i64],mut seen: Vec[i64],mut dest: Vec[i64]) -> i64 {
    dest.clear(); let closed=states[s+1]
    for j in 0..states[s] { dest.push(states[s+2+j]) }
    states.clear(); states.push(0); states.push(0)
    for j in 0..index.len() { index[j]=0 }
    for j in 0..seen.len() { seen[j]=0 }
    code.clear(); code.push(0); intern(mut states,dest,closed)
}
fn apply(mut rows: Vec[i64],to: i64,base: i64,src: i64,mask: i64,pos: i64,width: i64) {
    if src<0 {
        rows[to]=pos
        for k in 2..width { rows[to+k]= -1 }
    } else {
        let from=base+src*width
        if from!=to { for k in 0..width { rows[to+k]=rows[from+k] } }
    }
    if mask!=0 { for k in 2..width { if (mask & (1<<k))!=0 { rows[to+k]=pos } } }
}
pub fn find(r: Vec[i64],t: Bytes,from: i64,width: i64,longest: bool,guards: Vec[i64],mut states: Vec[i64],mut index: Vec[i64],mut code: Vec[i64],mut seen: Vec[i64],mut dest: Vec[i64],mut rows: Vec[i64],mut best: Vec[i64]) {
    best.clear(); let end=t.len(); var pos=from; var s=0; var base=0
    let bank=rows.len()/2
    let buckets=index.len()-256
    var anchor=0
    let endOnly=guards.len()==1 && (r[guards[0]+1]==36 || r[guards[0]+1]==122)
    if r[19]!=0 && r[r[19]]==24 {
        let node=r[r[19]+1]; let k=r[node+1]
        if k==65 || k==94 { anchor=2 }
    }
    while pos<=end {
        if s==0 {
            if r[13]!=0 {
                if pos==end { return }
                pos=t.find_byte(r[13]-1,pos)
                if pos<0 { return }
            } else if guards.len()==0 {
                // The first 256 cells memoize ASCII idle self-loops.
                while pos<end {
                    let c=t[pos]
                    if index[c]==0 { break }; pos+=1
                }
            } else if anchor!=0 && pos>0 {
                if t[pos-1]!=10 {
                    pos=t.find_byte(10,pos)
                    if pos<0 { return }; pos+=1
                }
            }
        }
        var x = -2; var key=0; var step=1
        if pos<end {
            x=t[pos]; key=x+2
            if x>=128 {
                x=regex.scalar(t,pos,end); key=x+258
                if x<0 { key=t[pos]+2 }
                if r[14]==0 { step=regex.width(x) }
            }
        }
        var ctx=0
        // A sole end assertion is already determined by the symbol key.
        if !endOnly {
            for j in 0..guards.len() {
                if boundary(r,guards[j],t,pos,end) { ctx=ctx | (1<<(j&31)) }
            }
        }
        let h=256+((s*173+ctx*257+key)&(buckets-1))
        var e=index[h]
        if e==0 || code[e]!=s || code[e+1]!=key || code[e+2]!=ctx || guards.len()>32 {
            if code.len()>262144 || states.len()>32768 {
                s=reset(s,mut states,mut index,mut code,mut seen,mut dest)
            }
            e=build(r,t,pos,x,key,ctx,s,longest,mut states,mut seen,mut dest,mut code); index[h]=e
            if s==0 && code[e+3]==0 && guards.len()==0 && x>=0 && x<128 { index[x]=1 }
        }
        s=code[e+3]
        if code[e+4]!=-2 {
            // Line existence needs neither the winning start nor a later
            // greedy acceptance. The end offset identifies its line.
            if width==0 { best.push(pos-1); best.push(pos); return }
            best.clear(); let src=code[e+4]; let mask=code[e+5]
            for k in 0..width {
                var v = -1
                if k==1 || (k==0 && src<0) || (mask & (1<<k))!=0 { v=pos }
                else if src>=0 { v=rows[base+src*width+k] }
                best.push(v)
            }
        }
        if width==0 { pos+=step; continue }
        let n=states[s]
        if n==0 {
            if s!=0 { return }
        } else if n==1 {
            // One-pass edge: retain unchanged registers in place.
            let src=code[e+6]; let mask=code[e+7]
            if src!=0 || mask!=0 { apply(mut rows,base,base,src,mask,pos,width) }
        } else {
            let next=bank-base
            for i in 0..n { apply(mut rows,next+i*width,base,code[e+6+i*2],code[e+7+i*2],pos,width) }
            base=next
        }
        pos+=step
    }
}

// Reuse the transition cache and both register banks across the file.
// For line selection there is no need to enumerate later hits on a line.
pub fn scan(r: Vec[i64],t: Bytes,each: bool,needStart: bool,mut hits: Vec[i64]) {
    var guards: Vec[i64]=Vec.new()
    let size=r.len()-r[15]
    for j in 0..size/6 {
        let pc=r[15]+6*j
        if r[pc]==24 { guards.push(r[pc+1]) }
    }
    var states: Vec[i64]=Vec.new(); states.push(0); states.push(0)
    var code: Vec[i64]=Vec.new(); code.push(0)
    var index: Vec[i64]=Vec.zeroed(4352)
    var seen: Vec[i64]=Vec.zeroed(size); var dest: Vec[i64]=Vec.new()
    var rows: Vec[i64]=Vec.zeroed(4*size); var best: Vec[i64]=Vec.new()
    var at=0; var width=2
    if !each && !needStart { width=0 }
    while at<t.len() {
        find(r,t,at,width,false,guards,states,index,code,seen,dest,rows,best)
        if best.len()==0 { break }
        hits.push(best[0]); hits.push(best[1]); at=best[1]
        if !each {
            let nl=t.find_byte(10,at); if nl<0 { break }; at=nl+1
        }
    }
}
