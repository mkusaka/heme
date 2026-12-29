use sparse
fn keep_edge(mut marks:Bytes,l:i64,r:i64,back:bool) {
    var certain=0
    for k in 0..(r-l) {
        var i=l+k
        if back { i=r-1-k }
        if marks[i]==1 { certain+=1; if certain==3 || k>=8 { break } }
        else { marks[i]=0; certain=0 }
    }
}
fn prune_noise(mut marks:Bytes,h:i64) {
    var at=h
    while at<marks.len() {
        if marks[at]!=1 { marks[at]=0; at+=1; continue }
        let lo=at; var maybe=0
        while at<marks.len() && marks[at]!=0 {
            if marks[at]==2 { maybe+=1 }; at+=1
        }
        var hi=at
        while hi>lo && marks[hi-1]==2 { hi-=1; marks[hi]=0; maybe-=1 }
        if maybe==0 { continue }
        var limit=1
        if 4*maybe<=hi-lo { limit+=sparse.root_scale((hi-lo)/4) }
        var i=lo
        while i<hi {
            if marks[i]==1 { i+=1; continue }
            let start=i
            while i<hi && marks[i]==2 { i+=1 }
            if i-start>=limit { for k in start..i { marks[k]=0 } }
        }
        keep_edge(mut marks,lo,hi,false); keep_edge(mut marks,lo,hi,true)
    }
}
pub fn compact(x:Vec[i64],y:Vec[i64],h:i64,n:i64,m:i64,size:i64,exact:bool,mut ids:Vec[i64],mut pos:Vec[i64]) {
    let many=5*sparse.root_scale((n-h)/64)
    var marks=Bytes.zeroed(n)
    if !exact {
        var count=Vec[i64].with_capacity(size)
        for k in 0..size { count.push(0) }
        for j in h..m { let id=y[j]; count[id]+=1 }
        for i in h..n {
            let id=x[i]; let c=count[id]
            if c==0 { marks[i]=1 } else if c>many { marks[i]=2 }
        }
        prune_noise(mut marks,h)
    }
    for i in h..n { if marks[i]==0 { ids.push(x[i]); pos.push(i) } }
}
