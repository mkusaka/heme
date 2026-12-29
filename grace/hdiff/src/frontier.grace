// Two Myers fronts in distances from their respective corners. Cross
// from the highest left diagonal down; odd distances use the forward x.
use sparse
// Adjacent cells of the previous depth flank one diagonal at this depth.
fn wave(a:Vec[i64],b:Vec[i64],l:i64,r:i64,u:i64,v:i64,mut row:Vec[i64],start:i64,end:i64,lo:i64,back:bool) {
    var prev=row[start]
    if back {
        var shift=v-r+lo
        for z in (start+1)..end {
            var x=prev+1; prev=row[z]
            if prev>x { x=prev }
            x=r-x
            var y=x+shift
            while x>l && y>u && a[x-1]==b[y-1] { x-=1; y-=1 }
            row[z]=r-x; shift+=2
        }
    } else {
        var shift=u-l-lo
        for z in (start+1)..end {
            var x=prev+1; prev=row[z]
            if prev>x { x=prev }
            x+=l
            var y=x+shift
            while x<r && y<v && a[x]==b[y] { x+=1; y+=1 }
            row[z]=x-l; shift-=2
        }
    }
}
fn furthest(row:Vec[i64],n:i64,m:i64,d:i64,back:bool,mut y:i64) -> i64 {
    var best=0; y=0
    for i in 0..(d+1) {
        var k=d-2*i
        if back { k= -k }
        if k>n || k< -m { continue }
        var x=row[(d+k)/2+1]
        if x>n { x=n }; if x>m+k { x=m+k }
        if x>=0 && x>=k && x+x-k>best+y { best=x; y=x-k }
    }
    best
}
fn bisect(a:Vec[i64],b:Vec[i64],l:i64,r:i64,u:i64,v:i64,mut mid:i64,limit:i64,exact:bool,mut work:i64,mut direction:i64) -> i64 {
    let n=r-l
    let m=v-u
    let delta=n-m
    let odd=(delta&1)!=0
    var f:Vec[i64]=Vec.zeroed(limit+2)
    var g:Vec[i64]=Vec.zeroed(limit+2)
    for d in 1..(limit+1) {
        var lo= -d; var hi=d
        if d>m { lo= -m+((d-m)&1) }
        if d>n { hi=n-((d-n)&1) }
        let cost=hi-lo+2
        if hi<lo || work<cost { return l }
        work-=cost
        let start=(d+lo)/2; let end=(d+hi)/2+2
        if hi==d || hi==n { f[end-1]= -1; g[end-1]= -1 }
        if lo== -d || lo== -m { f[start]= -1; g[start]= -1 }
        wave(a,b,l,r,u,v,mut f,start,end,lo,false)
        var h=d
        if odd { h-=1 } else { wave(a,b,l,r,u,v,mut g,start,end,lo,true) }
        var k=hi
        if delta+h<k { k=delta+h }
        var left=(d+k)/2+1; var right=(h+delta-k)/2+1
        while k>=lo && k>=delta-h {
            let x=f[left]
            let rev=n-g[right]
            if x>=rev {
                var p=rev
                if odd { p=x }
                if p>=0 && p<=n && p-k>=0 && p-k<=m { mid=u+p-k; return l+p }
            }
            k-=2; left-=1; right+=1
        }
        if odd { wave(a,b,l,r,u,v,mut g,start,end,lo,true) }
    }
    if exact { return l }
    var fy=0; var by=0
    let fx=furthest(f,n,m,limit,false,mut fy)
    let bx=furthest(g,n,m,limit,true,mut by)
    if fx+fy>bx+by { direction=1; mid=u+fy; return l+fx }
    direction=2; mid=v-by; r-bx
}
fn abs(x:i64) -> i64 { if x<0 { return -x }; x }
fn histogram_split(a:Vec[i64],b:Vec[i64],l:i64,r:i64,u:i64,v:i64,classes:i64,mut x:i64,mut y:i64) -> i64 {
    var head=Vec[i64].new(); var count=Bytes.zeroed(classes); var next=Vec[i64].new()
    for k in 0..classes { head.push(-1) }
    for k in l..r { next.push(-1) }
    var i=r
    while i>l {
        i-=1
        let id=a[i]
        if count[id]<64 { next[i-l]=head[id]; head[id]=i }
        if count[id]<=64 { count[id]=count[id]+1 }
    }
    let skew=abs(r-l-v+u)
    var best=0; var limit=64; var j=u
    while j<v {
        let id=b[j]; let c=count[id]
        if c==0 || c>limit { j+=1; continue }
        var step=j+1; var cur=head[id]
        while cur>=0 {
            var la=cur; var lb=j; var ra=cur+1; var rb=j+1
            while la>l && lb>u && a[la-1]==b[lb-1] { la-=1; lb-=1 }
            while ra<r && rb<v && a[ra]==b[rb] { ra+=1; rb+=1 }
            if rb>step { step=rb }
            let n=ra-la
            if n*2>=abs(la-l-lb+u)+abs(r-ra-v+rb)-skew && (n>best || (n==best && c<limit)) {
                best=n; x=la; y=lb; limit=c
            }
            cur=next[cur-l]
        }
        j=step
    }
    best
}
pub fn solve(a:Vec[i64],b:Vec[i64],pa:Vec[i64],pb:Vec[i64],mut ca:Bytes,mut cb:Bytes,l:i64,r:i64,u:i64,v:i64,classes:i64,cap:i64,mut work:i64) {
    var i=l; var j=u; var e=r; var t=v
    while i<e && j<t && a[i]==b[j] {
        let p=pa[i]; let q=pb[j]; ca[p]=0; cb[q]=0; i+=1; j+=1
    }
    while i<e && j<t && a[e-1]==b[t-1] {
        e-=1; t-=1; let p=pa[e]; let q=pb[t]; ca[p]=0; cb[q]=0
    }
    if i==e || j==t { return }
    var y=j
    var x=i; var n=0
    if work<=0 { return }
    let sum=e-i+t-j
    if cap==0 && classes>0 && e-i>64 && t-j>64 {
        work-=sum; if work<0 { work=0 }
        n=histogram_split(a,b,i,e,j,t,classes,mut x,mut y)
    }
    var limit=cap; var direction=0
    if limit==0 { limit=sparse.root_scale(sum); if limit<4096 { limit=4096 } }
    if limit>(sum+1)/2 { limit=(sum+1)/2 }
    if n==0 { x=bisect(a,b,i,e,j,t,mut y,limit,cap>0,mut work,mut direction) }
    else {
        for k in 0..n { let p=pa[x+k]; let q=pb[y+k]; ca[p]=0; cb[q]=0 }
    }
    if n>0 || ((x>i || y>j) && (x<e || y<t)) {
        var front=cap; var back=cap
        if direction==1 { front=limit }; if direction==2 { back=limit }
        solve(a,b,pa,pb,mut ca,mut cb,i,x,j,y,classes,front,mut work)
        solve(a,b,pa,pb,mut ca,mut cb,x+n,e,y+n,t,classes,back,mut work)
    }
}
