use lines
pub fn root_scale(rows:i64) -> i64 {
    var n=rows; var k=1
    while n>=4 { n/=4; k*=2 }
    k
}
fn row(d:i64) -> i64 { d*(d+1)/2 }
fn from_delete(trace:Vec[i64],base:i64,d:i64,p:i64) -> bool {
    p>0 && (p==d || trace[base+p-1]>=trace[base+p])
}
// Mark the snakes only after reaching the far corner. A trace miss leaves
// both change maps untouched for linear-space bisection.
fn traceback(trace:Vec[i64],h:i64,g:i64,n:i64,m:i64,distance:i64,deletes:i64,mut ca:Bytes,mut cb:Bytes) {
    var d=distance; var p=deletes; var x=n; var y=m
    while d>0 {
        let base=row(d-1)
        let del=from_delete(trace,base,d,p)
        if del { p-=1 }
        var stop=trace[base+p]
        if del { stop+=1 }
        while x>stop { x-=1; y-=1; ca[h+x]=0; cb[g+y]=0 }
        if del { x-=1 } else { y-=1 }
        d-=1
    }
    while x>0 { x-=1; y-=1; ca[h+x]=0; cb[g+y]=0 }
}
pub fn append_sparse(a:Bytes,b:Bytes,s:Vec[i64],t:Vec[i64],o:Vec[i64],h:i64,g:i64,n:i64,m:i64,mut ca:Bytes,mut cb:Bytes) -> bool {
    var limit=4*root_scale(n+m)
    if limit<16 { limit=16 }; if limit>640 { limit=640 }
    if n-m>limit || m-n>limit { return false }
    // Only states that can still reach (n,m) within limit matter.
    // Keep triangular addressing for traceback; every predecessor of a
    // retained state also lies inside these two bounds.
    let maxDel=(limit+n-m)/2; let maxIns=(limit+m-n)/2
    var trace:Vec[i64]=Vec.zeroed(row(limit+1))
    var first=0
    while first<n && first<m && lines.matches(a,b,s,t,h+first,g+first,o) { first+=1 }
    trace[0]=first
    for d in 1..(limit+1) {
        let base=row(d-1)
        var best=first
        var lo=d-maxIns; if lo<0 { lo=0 }
        var hi=d; if hi>maxDel { hi=maxDel }
        let dest=row(d)
        for p in lo..(hi+1) {
            var x=0
            if from_delete(trace,base,d,p) { x=trace[base+p-1]+1 } else { x=trace[base+p] }
            var y=x+d-2*p
            while x<n && y<m && lines.matches(a,b,s,t,h+x,g+y,o) {
                x+=1; y+=1
                while x+64<=n && y+64<=m {
                    let i=h+x; let j=g+y; let len=s[i+64]-s[i]
                    if len!=t[j+64]-t[j] || !a.slice_eq(s[i],len,b,t[j]) { break }
                    x+=64; y+=64
                }
            }
            trace[dest+p]=x
            if x==n && y==m { traceback(trace,h,g,n,m,d,p,mut ca,mut cb); return true }
            if x>best { best=x }
        }
        if d==32 && best<=first+32 { return false }
    }
    false
}
