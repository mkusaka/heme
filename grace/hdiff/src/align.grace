use std.collections.{HashMap}
use lines
use frontier
use classes
use sparse
use patience
use resync

// Hash buckets point to representatives in a shared normalized byte pool.
fn classify(d:Bytes,s:Vec[i64],o:Vec[i64],h:i64,last:i64,mut pool:Bytes,mut starts:Vec[i64],mut links:Vec[i64],mut tab:HashMap,mut ids:Vec[i64]) {
    for i in 0..h { ids.push(-1) }
    for i in h..last {
        let p=pool.len()
        var end=s[i+1]
        if o[3]>0 {
            if d[end-1]==10 { end-=1 }
            while end>s[i] && lines.white(d[end-1]) { end-=1 }
        }
        if o[3]<2 && o[105]==0 { lines.append(mut pool,d,s[i],end) }
        else {
            var pending=false
            for j in s[i]..end {
                var c=d[j]
                if o[3]>=2 && lines.white(c) { pending=o[3]==2; continue }
                if pending { pool.push(32); pending=false }
                if o[105]>0 && c>=65 && c<=90 { c+=32 }
                pool.push(c)
            }
        }
        let n=pool.len()-p
        let hash=pool.slice_hash(p,n)
        let first=tab.get_or(hash,-1)
        var id=first
        while id>=0 {
            if starts[id+1]-starts[id]==n && pool.slice_eq(p,n,pool,starts[id]) { break }
            id=links[id]
        }
        if id<0 {
            id=links.len(); tab.insert(hash,id); links.push(first); starts.push(pool.len())
        } else { pool.set_len(p) }
        ids.push(id)
    }
}
fn slide(ids:Vec[i64],mut ch:Bytes,opp:Bytes,h:i64,n:i64,m:i64) {
    var i=h; var j=h
    while i<n {
        while i<n && ch[i]==0 {
            while j<m && opp[j]!=0 { j+=1 }
            i+=1; j+=1
        }
        if i==n { break }
        var start=i
        while i<n && ch[i]!=0 { i+=1 }
        while j<m && opp[j]!=0 { j+=1 }
        var stop=-1
        while true {
            let size=i-start
            while start>h && ids[start-1]==ids[i-1] {
                start-=1; i-=1; ch[start]=1; ch[i]=0
                while start>h && ch[start-1]!=0 { start-=1 }
                j-=1
                while j>h && opp[j]!=0 { j-=1 }
            }
            stop=-1
            if j>h && opp[j-1]!=0 { stop=i }
            while i<n && ids[start]==ids[i] {
                ch[start]=0; ch[i]=1; start+=1; i+=1
                while i<n && ch[i]!=0 { i+=1 }
                j+=1
                while j<m && opp[j]!=0 { stop=i; j+=1 }
            }
            if i-start==size { break }
        }
        while stop>=0 && stop<i {
            start-=1; i-=1; ch[start]=1; ch[i]=0; j-=1
            while j>h && opp[j]!=0 { j-=1 }
        }
    }
}
fn same(a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],i:i64,j:i64) -> bool {
    let n=s[i+1]-s[i]
    n==t[j+1]-t[j] && a.slice_eq(s[i],n,b,t[j])
}
// If the subsequences of shared classes coincide, keeping every shared
// line is exact even across a very large disjoint rewrite.
fn try_exact_in_order(x:Vec[i64],y:Vec[i64],h:i64,n:i64,m:i64,size:i64,mut ca:Bytes,mut cb:Bytes) -> bool {
    var mask=Bytes.zeroed(size)
    for i in h..n { let id=x[i]; mask[id]=1 }
    for j in h..m { let id=y[j]; mask[id]=mask[id]|2 }
    var i=h; var j=h
    while true {
        while i<n { let id=x[i]; if mask[id]==3 { break }; i+=1 }
        while j<m { let id=y[j]; if mask[id]==3 { break }; j+=1 }
        if i==n || j==m { break }
        if x[i]!=y[j] { return false }
        i+=1; j+=1
    }
    if i<n || j<m { return false }
    for p in h..n { let id=x[p]; if mask[id]==3 { ca[p]=0 } }
    for p in h..m { let id=y[p]; if mask[id]==3 { cb[p]=0 } }
    true
}
fn class_range(x:Vec[i64],y:Vec[i64],h:i64,n:i64,m:i64,size:i64,exact:bool,mut work:i64,mut ca:Bytes,mut cb:Bytes) {
    if h==n || h==m { return }
    if exact && try_exact_in_order(x,y,h,n,m,size,mut ca,mut cb) {
        slide(x,mut ca,cb,h,n,m); slide(y,mut cb,ca,h,m,n); return
    }
    var aa=Vec[i64].new(); var bb=Vec[i64].new()
    var pa=Vec[i64].new(); var pb=Vec[i64].new()
    classes.compact(x,y,h,n,m,size,exact,mut aa,mut pa)
    classes.compact(y,x,h,m,n,size,exact,mut bb,mut pb)
    var kinds=size
    if exact || (size*64<=aa.len() && size*64<=bb.len()) { kinds=0 }
    var l=0; var u=0; var r=aa.len(); var v=bb.len()
    while l<r && u<v && aa[l]==bb[u] {
        let a=pa[l]; let b=pb[u]; ca[a]=0; cb[b]=0; l+=1; u+=1
    }
    while l<r && u<v && aa[r-1]==bb[v-1] {
        r-=1; v-=1; let a=pa[r]; let b=pb[v]; ca[a]=0; cb[b]=0
    }
    if kinds>0 && r-l+v-u>=128 && r>l && v>u {
        let chain=patience.anchors(x,y,pa,pb,l,r,u,v,h,n,m,size)
        var k=chain.len()
        while k>0 {
            k-=2
            let i=chain[k]; let j=chain[k+1]
            frontier.solve(aa,bb,pa,pb,mut ca,mut cb,i+1,r,j+1,v,kinds,0,mut work)
            let a=pa[i]; let b=pb[j]; ca[a]=0; cb[b]=0; r=i; v=j
        }
    }
    var cap=0
    if exact { cap=n+m }
    frontier.solve(aa,bb,pa,pb,mut ca,mut cb,l,r,u,v,kinds,cap,mut work)
    slide(x,mut ca,cb,h,n,m); slide(y,mut cb,ca,h,m,n)
}
fn classified(a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],o:Vec[i64],h:i64,n:i64,m:i64,exact:bool,mut work:i64,mut ca:Bytes,mut cb:Bytes) {
    var pool=Bytes.with_capacity(s[n]-s[h]+t[m]-t[h])
    var starts=Vec[i64].new(); starts.push(0)
    var links=Vec[i64].new(); var tab=HashMap.new()
    var x=Vec[i64].new(); var y=Vec[i64].new()
    classify(a,s,o,h,n,mut pool,mut starts,mut links,mut tab,mut x)
    classify(b,t,o,h,m,mut pool,mut starts,mut links,mut tab,mut y)
    class_range(x,y,h,n,m,links.len(),exact,mut work,mut ca,mut cb)
}
fn small_box(x:Bytes,y:Bytes,s:Vec[i64],t:Vec[i64],o:Vec[i64],i:i64,j:i64,di:i64,dj:i64,mut work:i64,mut ca:Bytes,mut cb:Bytes) -> i64 {
    var a=Vec[i64].with_capacity(di+1); var b=Vec[i64].with_capacity(dj+1)
    var left=Bytes.zeroed(di); var right=Bytes.zeroed(dj)
    for k in 0..di { a.push(s[i+k]); left[k]=1 }; a.push(s[i+di])
    for k in 0..dj { b.push(t[j+k]); right[k]=1 }; b.push(t[j+dj])
    classified(x,y,a,b,o,0,di,dj,false,mut work,mut left,mut right)
    ca.copy_from(i,left,0,di); cb.copy_from(j,right,0,dj)
    let del=left.count_byte(1); let ins=right.count_byte(1)
    if del>ins { return del }; ins
}
// Provisional local matches are discarded together on excessive skew.
fn sync_range(x:Bytes,y:Bytes,s:Vec[i64],t:Vec[i64],o:Vec[i64],h:i64,n:i64,m:i64,mut work:i64,mut ca:Bytes,mut cb:Bytes) -> bool {
    var i=h; var j=h; var lost=0; var wide=0; var probed=false
    var short=n-h
    if m<n { short=m-h }
    while i<n && j<m {
        while i<n && j<m {
            if i+64<=n && j+64<=m && s[i+64]-s[i]==t[j+64]-t[j] && x.slice_eq(s[i],s[i+64]-s[i],y,t[j]) {
                for k in 0..64 { ca[i+k]=0; cb[j+k]=0 }
                i+=64; j+=64
            } else {
                if !lines.matches(x,y,s,t,i,j,o) { break }
                ca[i]=0; cb[j]=0; i+=1; j+=1
            }
        }
        if i==n || j==m { return true }
        let step=resync.find_local_resync(x,y,s,t,o,i,j,n,m,i-h>=64 && lost*8<=i-h)
        let di=step>>16; let dj=step&65535
        if !probed && (step<0 || (di+dj>2 && di+dj<=24)) {
            probed=true
            if sparse.append_sparse(x,y,s,t,o,i,j,n-i,m-j,mut ca,mut cb) { return true }
        }
        if step<0 { return false }
        var cost=di+dj
        if di==0 || dj==0 { if cost>4 { wide+=cost } }
        else if di==1 && dj==1 { cost=1 }
        else {
            cost=small_box(x,y,s,t,o,i,j,di,dj,mut work,mut ca,mut cb)
            if di-dj>4 || dj-di>4 || cost*3>di*2 || cost*3>dj*2 { wide+=cost }
        }
        lost+=cost; i+=di; j+=dj
        if wide>short/64 || lost>short/8 || (i-h>=128 && lost*8>i-h) { return i==n || j==m }
        if di>0 && dj>0 && ca[i-1]!=cb[j-1] {
            if ca[i-1]!=0 {
                var k=i-1
                while k>i-di && ca[k-1]!=0 { k-=1 }
                while i<n && j<m && lines.matches(x,y,s,t,i,j,o) && lines.matches(x,x,s,s,k,i,o) { ca[k]=0; ca[i]=1; cb[j]=0; i+=1; j+=1; k+=1 }
            } else {
                var k=j-1
                while k>j-dj && cb[k-1]!=0 { k-=1 }
                while i<n && j<m && lines.matches(x,y,s,t,i,j,o) && lines.matches(y,y,t,t,k,j,o) { cb[k]=0; cb[j]=1; ca[i]=0; i+=1; j+=1; k+=1 }
            }
        }
    }
    true
}
// Flat change records: [a0,a1,b0,b1,ignored].
pub fn compare(a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],o:Vec[i64]) -> Vec[i64] {
    var edits=Vec[i64].new()
    var n=s.len()-1; var m=t.len()-1; var h=0
    while h<n && h<m && same(a,b,s,t,h,h) { h+=1 }
    if h==n && h==m { return edits }
    var tail=0
    while n>h && m>h && same(a,b,s,t,n-1,m-1) { n-=1; m-=1; tail+=1 }
    if h>o[1] { h-=o[1] } else { h=0 }
    if tail>o[1] { tail=o[1] }
    n+=tail; m+=tail
    var ca=Bytes.zeroed(n); var cb=Bytes.zeroed(m)
    for i in h..n { ca[i]=1 }
    for j in h..m { cb[j]=1 }
    let exact=o[100]>0
    var work=1500000000
    if exact { work=9223372036854775807 }
    var solved=false
    if exact { solved=sparse.append_sparse(a,b,s,t,o,h,h,n-h,m-h,mut ca,mut cb) }
    else if n+m-2*h>=512 {
        solved=sync_range(a,b,s,t,o,h,n,m,mut work,mut ca,mut cb)
        if !solved {
            for k in h..n { ca[k]=1 }
            for k in h..m { cb[k]=1 }
        }
    }
    if !solved {
        classified(a,b,s,t,o,h,n,m,exact,mut work,mut ca,mut cb)
    }
    var i=h; var j=h
    while i<n || j<m {
        let l=i; let u=j
        while i<n && ca[i]!=0 { i+=1 }
        while j<m && cb[j]!=0 { j+=1 }
        if i>l || j>u {
            edits.push(l); edits.push(i); edits.push(u); edits.push(j)
            if o[66]>0 && lines.blank(a,s[l],s[i],o[3]) && lines.blank(b,t[u],t[j],o[3]) { edits.push(1) } else { edits.push(0) }
        }
        i+=1; j+=1
    }
    edits
}
