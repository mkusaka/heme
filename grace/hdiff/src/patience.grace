// Compact positions unique on both sides, then retain a longest increasing
// subsequence of left positions in right-file order. The result is a flat
// list of pairs, empty when the displacement would cost more than it saves.
fn abs(x:i64) -> i64 { if x<0 { return -x }; x }
fn positions(d:Vec[i64],start:i64,end:i64,size:i64) -> Vec[i64] {
    var pos=Vec[i64].with_capacity(size)
    for k in 0..size { pos.push(-1) }
    for i in start..end {
        let id=d[i]
        if pos[id]== -1 { pos[id]=i } else { pos[id]= -2 }
    }
    pos
}
pub fn anchors(a:Vec[i64],b:Vec[i64],pa:Vec[i64],pb:Vec[i64],l:i64,r:i64,u:i64,v:i64,start:i64,n:i64,m:i64,size:i64) -> Vec[i64] {
    let left=positions(a,start,n,size); let right=positions(b,start,m,size)
    var tails=Vec[i64].new(); var values=Vec[i64].new()
    var prev=Vec[i64].new(); var ax=Vec[i64].new(); var by=Vec[i64].new()
    for j in u..v {
        let pos=pb[j]; let id=b[pos]
        let ai=left[id]
        if ai<0 || right[id]<0 { continue }
        var lo=0; var hi=tails.len()
        while lo<hi {
            let mid=(lo+hi)/2
            if values[mid]<ai { lo=mid+1 } else { hi=mid }
        }
        if lo==0 { prev.push(-1) } else { prev.push(tails[lo-1]) }
        if lo==tails.len() { tails.push(ax.len()); values.push(ai) }
        else { tails[lo]=ax.len(); values[lo]=ai }
        ax.push(ai); by.push(j)
    }
    var result=Vec[i64].new()
    let count=tails.len()
    if count<8 || (count*64<r-l && count*64<v-u) { return result }
    var at=tails[count-1]; var p=count
    while at>=0 { p-=1; tails[p]=at; at=prev[at] }
    var i=l; var j=u; var skew=0
    for k in 0..count {
        let idx=tails[k]; let ai=ax[idx]; let bj=by[idx]
        while i<r && pa[i]<ai { i+=1 }
        if i==r || pa[i]!=ai { return Vec[i64].new() }
        if k==0 { skew=abs(i-l-bj+u) }
        else { skew+=abs(i-result[2*k-2]-bj+result[2*k-1]) }
        result.push(i); result.push(bj); j=bj+1; i+=1
    }
    skew+=abs(r-i-v+j)
    if skew>abs(r-l-v+u)+count*2 { return Vec[i64].new() }
    result
}
