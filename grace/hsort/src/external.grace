use std.sys
use compare
use cli
pub fn ext_limits(o: Vec[i64], n: i64, rows: i64) {
    if o[3]!=0 { return }
    var spill = false
    if o[6]==0 && rows>1 {
        var work = 536870912
        var cost = 32
        if o[7]!=0 {
            var workers = o[9]
            if workers==0 { workers = sys.cpu_count(); if workers>8 { workers = 8 } }
            if workers>32 { workers = 32 }
            var w = 1
            while w<workers { w *= 2; cost += 32 }
            if workers<=1 { cost = 48 }
            var bytes = o[7]
            if bytes<34*o[8] { bytes = 34*o[8] }
            if bytes>work { bytes = work }
            work = bytes+32-bytes%32-cost-2
            if work<cost+1 { work = cost+1 }
        }
        spill = n+cost*rows>work
    }
    if spill { cli.fault("spilling to temporary files is not supported in this Grace port") }
}
fn winner(d: Bytes, s: Vec[i64], o: Vec[i64], rows: Vec[i64], left: i64, right: i64) -> i64 {
    if left<0 { return right }
    if right<0 || compare.cmp_slices_full(d,s,o,rows[left],rows[right])<=0 { return left }
    right
}
// Tournament leaves are in file order; left wins ties, including -u.
fn ext_merge_paths(d: Bytes, s: Vec[i64], o: Vec[i64], cuts: Vec[i64], mut rows: Vec[i64], mut tmp: Vec[i64], at: i64, run_count: i64) {
    var width = 1
    while width<run_count { width *= 2 }
    var tree: Vec[i64] = Vec.zeroed(width*2)
    var lo = 0
    if at>0 { lo = cuts[at-1] }
    var start = lo
    for j in 0..width {
        tree[width+j] = -1
        if j<run_count {
            if cuts[at+j]>start { tree[width+j] = start }
            start = cuts[at+j]
        }
    }
    var i = width
    while i>1 {
        i -= 1
        tree[i] = winner(d,s,o,rows,tree[i*2],tree[i*2+1])
    }
    for j in lo..start {
        let best = tree[1]
        tmp[j] = rows[best]
        i = 1
        while i<width {
            i *= 2
            if tree[i]!=best { i += 1 }
        }
        tree[i] = best+1
        if tree[i]>=cuts[at+i-width] { tree[i] = -1 }
        while i>1 {
            i = i/2
            tree[i] = winner(d,s,o,rows,tree[i*2],tree[i*2+1])
        }
    }
    for j in lo..start { rows[j] = tmp[j] }
}
// Keep intermediate runs in the row plane. Each pass reduces only the
// prefix necessary to reach the requested fan-in, as in ext_merge_queue.
pub fn ext_merge_files(d: Bytes, s: Vec[i64], o: Vec[i64], cuts: Vec[i64], mut rows: Vec[i64]) {
    var tmp: Vec[i64] = Vec.zeroed(rows.len())
    var ends: Vec[i64] = Vec.zeroed(cuts.len())
    for i in 0..cuts.len() { ends[i] = cuts[i] }
    var total = cuts.len()
    let batch = o[8]
    while total>batch {
        var at = 0
        var used = 0
        while at<total {
            let need = total-at+used-batch
            var runs = 1
            if need>0 && at+1<total {
                runs = need+1
                if runs>batch { runs = batch }
                if runs>total-at { runs = total-at }
                ext_merge_paths(d,s,o,ends,rows,tmp,at,runs)
            }
            at += runs
            ends[used] = ends[at-1]
            used += 1
        }
        total = used
    }
    ext_merge_paths(d,s,o,ends,rows,tmp,0,total)
}
