use compare
use key
use version
use std.bits
use std.time
pub fn rdx_index(mut d: Bytes, o: Vec[i64], mut spans: Vec[i64], mut rows: Vec[i64]) {
    let n = d.len()
    let seed = time.now_ns()
    var start = 0
    while start<n {
        let end = d.find_byte(o[2],start)
        rows.push(spans.len())
        spans.push(start)
        spans.push(end)
        var k = 10
        while k<o.len() {
            key.key_extract(d,start,end,o,k,seed,spans)
            k += 5
        }
        start = end+1
    }
}
fn rdx_insertion(d: Bytes, s: Vec[i64], o: Vec[i64], mut a: Vec[i64], l: i64, h: i64) {
    for i in l..h {
        let x = a[i]
        var j = i
        while j>l && compare.cmp_slices_full(d,s,o,x,a[j-1])<0 {
            a[j] = a[j-1]
            j -= 1
        }
        a[j] = x
    }
}
// Stable comparison refinement for unencoded version keys and deep tries.
fn rdx_refine(d: Bytes, s: Vec[i64], o: Vec[i64], mut a: Vec[i64], mut tmp: Vec[i64], l: i64, h: i64) {
    if h-l<=20 { rdx_insertion(d,s,o,a,l,h); return }
    let m = (l+h)/2
    rdx_refine(d,s,o,a,tmp,l,m)
    rdx_refine(d,s,o,a,tmp,m,h)
    if compare.cmp_slices_full(d,s,o,a[m-1],a[m])<=0 { return }
    var p = l
    var q = m
    for i in l..h {
        if q==h || (p<m && compare.cmp_slices_full(d,s,o,a[p],a[q])<=0) { tmp[i] = a[p]; p += 1 }
        else { tmp[i] = a[q]; q += 1 }
    }
    for i in l..h { a[i] = tmp[i] }
}
fn bucket(d: Bytes, s: Vec[i64], id: i64, skip: i64, rev: bool) -> i64 {
    var v = 0
    let at = s[id]+skip
    if at<s[id+1] { v = d[at]+1 }
    if rev { return 256-v }
    v
}
// A separate packed plane lets the version pass refine only collisions.
fn rdx_level(d: Bytes, s: Vec[i64], o: Vec[i64], mut a: Vec[i64], mut tmp: Vec[i64], packed: Vec[i64], step: i64, l: i64, h: i64) {
    if h-l<=32 { rdx_insertion(d,s,o,a,l,h); return }
    let first = packed[a[l]/step]
    var diff = 0
    for i in l..h { diff = diff | (packed[a[i]/step] ^ first) }
    if diff==0 { rdx_refine(d,s,o,a,tmp,l,h); return }
    let shift = 56-(bits.clz(diff)/8)*8
    var ends: Vec[i64] = Vec.zeroed(256)
    for i in l..h {
        let b = (packed[a[i]/step] >> shift) & 255
        ends[b] += 1
    }
    var pos = l
    for j in 0..256 {
        let size = ends[j]
        ends[j] = pos
        pos += size
    }
    for i in l..h {
        let b = (packed[a[i]/step] >> shift) & 255
        tmp[ends[b]] = a[i]
        ends[b] += 1
    }
    for i in l..h { a[i] = tmp[i] }
    pos = l
    for j in 0..256 {
        let e = ends[j]
        if e-pos>1 { rdx_level(d,s,o,a,tmp,packed,step,pos,e) }
        pos = e
    }
}
// MSD stable distribution. The extra sentinel distinguishes a NUL byte
// from a key end. Skip equal eight-byte packs before counting a level.
fn rdx_msd(d: Bytes, s: Vec[i64], o: Vec[i64], mut a: Vec[i64], mut tmp: Vec[i64], l: i64, h: i64, t: i64, off: i64, depth: i64) {
    if h-l<2 { return }
    if h-l<=32 { rdx_insertion(d,s,o,a,l,h); return }
    var f = o[0] & 512
    if t>0 { f = o[9+t/2*5] }
    if (f & 384)==256 || depth>96 { rdx_refine(d,s,o,a,tmp,l,h); return }
    let rev = (f & 512)!=0
    var skip = off
    let first = a[l]+t
    let p = s[first]
    var common = s[first+1]-p
    for i in l..h {
        if common<=skip { break }
        let id = a[i]+t
        let b = s[id]
        if s[id+1]-b<common { common = s[id+1]-b }
        var j = skip
        while j+8<=common && d.read_u64_le(p+j)==d.read_u64_le(b+j) { j += 8 }
        while j<common && d[p+j]==d[b+j] { j += 1 }
        common = j
    }
    skip = common
    var ends: Vec[i64] = Vec.zeroed(257)
    for i in l..h {
        let k = bucket(d,s,a[i]+t,skip,rev)
        ends[k] += 1
    }
    var pos = l
    for i in 0..257 {
        let n = ends[i]
        ends[i] = pos
        pos += n
    }
    for i in l..h {
        let k = bucket(d,s,a[i]+t,skip,rev)
        tmp[ends[k]] = a[i]
        ends[k] += 1
    }
    for i in l..h { a[i] = tmp[i] }
    pos = l
    for i in 0..257 {
        let end = ends[i]
        if end-pos>1 {
            if (!rev && i==0) || (rev && i==256) {
                if t!=0 {
                    if 14+t/2*5<o.len() { rdx_msd(d,s,o,a,tmp,pos,end,t+2,0,depth+1) }
                    else if o[4]==0 && o[5]==0 { rdx_msd(d,s,o,a,tmp,pos,end,0,0,depth+1) }
                }
            } else { rdx_msd(d,s,o,a,tmp,pos,end,t,skip+1,depth+1) }
        }
        pos = end
    }
}
pub fn rdx_sort(d: Bytes, s: Vec[i64], o: Vec[i64], mut a: Vec[i64]) {
    var asc = true
    var desc = true
    for i in 1..a.len() {
        let r = compare.cmp_slices_full(d,s,o,a[i-1],a[i])
        if r>0 { asc = false } else { desc = false }
        if !asc && !desc { break }
    }
    if asc { return }
    if desc {
        for i in 0..(a.len()/2) {
            let x = a[i]
            a[i] = a[a.len()-1-i]
            a[a.len()-1-i] = x
        }
        return
    }
    var tmp: Vec[i64] = Vec.zeroed(a.len())
    if (o[14] & 384)==256 && a.len()>32 {
        let step = 2+(o.len()-10)/5*2
        var packed: Vec[i64] = Vec.with_capacity(a.len())
        var mask = 0
        if (o[14] & 512)!=0 { mask = -1 }
        for i in 0..a.len() {
            let id = i*step+2
            packed.push(version.rdx_version_0(d,s[id],s[id+1]) ^ mask)
        }
        rdx_level(d,s,o,a,tmp,packed,step,0,a.len())
    } else { rdx_msd(d,s,o,a,tmp,0,a.len(),2,0,0) }
}
