// Lazy ordered subset machine for sed's byte dialect. A row is an ordered
// vector of continuations *before* epsilon expansion. A transition also
// describes a parallel copy of origin registers and the Save tags on each
// winning arc. Slot zero means the fresh start injected at this position.
use regex
use std.bits

fn context(x: i64) -> i64 {
    if x == 0 { return 1 }
    if x == 10 { return 2 }
    if x == 13 { return 3 }
    if x == 95 || (x >= 48 && x <= 57) || ((x|32) >= 97 && (x|32) <= 122) { return 4 }
    5
}

// Workspace header: hash buckets, stride, first row, reserved, history,
// seen, temporary PC/source/tag triples, register bank size. Each row
// contains next row, length, PCs, then its initially vacant edge slots.
fn bucket(w: Vec[i64], n: i64) -> i64 {
    var h = n
    for i in 0..n { h = (h*31+w[w[6]+3*i])&1023 }
    w[0]+h
}
fn row(mut w: Vec[i64], n: i64) -> i64 {
    let base = w.len()
    let b = bucket(w,n)
    let link = w[b]
    w[b] = base
    w.push(link); w.push(n)
    for i in 0..n { w.push(w[w[6]+3*i]) }
    let stride = w[1]
    for i in 0..stride { w.push(0) }
    base
}

fn init(r: Vec[i64], mut w: Vec[i64]) {
    w.clear()
    let size = (r.len()-r[15])/6+1
    for i in 0..10+6*size { w.push(0) }
    w[1] = if r[7] == 0 { 257 } else { 1542 }
    w[5] = 10+2*size; w[6] = 10+3*size; w[7] = size
    w[4] = w.len()
    if r[2] > 0 { for i in 0..4096 { w.push(0) } }
    w[0] = w.len()
    for i in 0..1024 { w.push(0) }
    let first = row(mut w,0)
    w[2] = first
}

// Expand in Thompson priority order. An active nullable loop can still
// take its exit; all other second visits lose to the first thread.
fn visit(r: Vec[i64], t: Bytes, begin: i64, at: i64, end: i64, start: i64, source: i64, mask: i64, mut w: Vec[i64], edge: i64) {
    var pc = start
    var tags = mask
    while true {
        let index = w[5]+(pc-r[15])/6
        if w[index] == edge { return }
        if w[index] == -edge { pc = r[pc+3]; continue }
        w[index] = edge
        let op = r[pc]; let a = r[pc+1]; let b = r[pc+2]
        if op == 22 {
            if r[pc+3] != 0 { w[index] = -edge }
            visit(r,t,begin,at,end,a,source,tags,mut w,edge)
            w[index] = edge
        } else if op == 23 {
            if a < 62 { tags = tags | (1<<a) }
        } else if op == 24 {
            if !regex.assertion(r,a,t,begin,at,end) { return }
        } else if op == 25 {
            w[edge+1] = source; w[edge+2] = tags
            return
        } else {
            if at < end && !(r[10] == 2 && t[at] == 0) && regex.holds(r,a,t[at]) {
                let p = w[6]+3*w[8]
                w[p] = b; w[p+1] = source; w[p+2] = tags
                w[8] += 1
            }
            return
        }
        pc = b
    }
}

fn build(r: Vec[i64], t: Bytes, begin: i64, at: i64, end: i64, state: i64, key: i64, mut w: Vec[i64]) -> i64 {
    let edge = w.len()
    w.push(0); w.push(-1); w.push(0)
    w[8] = 0
    let count = w[state+1]
    for j in 0..count { visit(r,t,begin,at,end,w[state+2+j],j+1,0,mut w,edge) }
    visit(r,t,begin,at,end,r[6],0,0,mut w,edge)
    let n = w[8]
    var dest = w[bucket(w,n)]
    while dest != 0 {
        if w[dest+1] == n {
            var j = 0
            while j < n && w[dest+2+j] == w[w[6]+3*j] { j += 1 }
            if j == n { break }
        }
        dest = w[dest]
    }
    // Source/tag pairs follow the accepting pair, indexed from one.
    for j in 0..n {
        let p = w[6]+3*j
        w.push(w[p+1]); w.push(w[p+2])
    }
    if dest == 0 { dest = row(mut w,n) }
    w[edge] = dest; w[key] = edge
    edge
}

// Retain the frontier and its origin registers across cache eviction.
fn recycle(r: Vec[i64], state: i64, bank: i64, mut w: Vec[i64]) -> i64 {
    let count = w[state+1]
    var carry: Vec[i64] = Vec.with_capacity(2*count)
    for i in 0..count { carry.push(w[state+2+i]); carry.push(w[bank+1+i]) }
    init(r,mut w)
    if count == 0 { return w[2] }
    for i in 0..count { w[w[6]+3*i] = carry[2*i]; w[bank+1+i] = carry[2*i+1] }
    row(mut w,count)
}

// Return 0 on miss, 1 on success, 2 when the winning path outlived
// the tag ring or save mask and requires a bounded Pike replay.
pub fn locate(r: Vec[i64], t: Bytes, begin: i64, from: i64, end: i64, groups: bool, mut w: Vec[i64], mut cap: Vec[i64]) -> i64 {
    if end-from < r[17] { return 0 }
    if w.len() == 0 { init(r,mut w) }
    let first = w[2]; let hist = w[4]
    var state = first
    var bank = 10; var other = 10+w[7]
    var lo = end+1; var hi = -1; var win = 0
    var at = from; var oldest = from
    while at <= end {
        var x = 256
        if at < end { x = t[at] }
        if r[7] != 0 && at > begin { x += 257*context(t[at-1]) }
        var key = state+2+w[state+1]+x
        var edge = w[key]
        if edge == 0 {
            if w.len()-first > 2097152 {
                state = recycle(r,state,bank,mut w)
                oldest = at
                key = state+2+w[state+1]+x
            }
            edge = build(r,t,begin,at,end,state,key,mut w)
        }
        w[bank] = at
        let accept = w[edge+1]
        if accept >= 0 && w[bank+accept] <= lo {
            lo = w[bank+accept]; hi = at; win = edge
        }
        state = w[edge]
        if state == first {
            if hi >= 0 { break }
        } else {
            let origin = w[bank+w[edge+3]]
            if origin > lo { break }
            w[other+1] = origin
            for j in 2..w[state+1]+1 { w[other+j] = w[bank+w[edge+1+2*j]] }
            let tmp = other; other = bank; bank = tmp
            if groups { w[hist+(at&4095)] = edge }
        }
        at += 1
    }
    if hi < 0 { return 0 }
    cap[0] = lo; cap[1] = hi
    if !groups { return 1 }
    if r[2] > 30 { return 2 }
    if lo < oldest || at-lo > 4096 {
        if one_pass(r,t,begin,end,mut w,mut cap) { return 1 }
        return 2
    }
    // Trace only the selected path. Last write wins for repeated groups.
    for j in 2..cap.len() { cap[j] = -1 }
    var slot = 0; var pos = hi
    while true {
        let p = win+1+2*slot
        var tags = w[p+1]
        while tags != 0 {
            let tag = bits.ctz(tags)
            if cap[tag] < 0 { cap[tag] = pos }
            tags = tags & (tags-1)
        }
        if pos == lo { break }
        slot = w[p]; pos -= 1; win = w[hist+(pos&4095)]
    }
    1
}

// Long spans need no tag history if the anchored thread has just one
// consuming successor at each step. Later injected starts sort after it.
fn one_pass(r: Vec[i64], t: Bytes, begin: i64, end: i64, mut w: Vec[i64], mut cap: Vec[i64]) -> bool {
    for j in 2..cap.len() { cap[j] = -1 }
    var state = w[2]; var source = 0
    for at in cap[0]..cap[1]+1 {
        var x = 256
        if at < end { x = t[at] }
        if r[7] != 0 && at > begin { x += 257*context(t[at-1]) }
        let key = state+2+w[state+1]+x
        var edge = w[key]
        if edge == 0 {
            if w.len()-w[2] > 2097152 { return false }
            edge = build(r,t,begin,at,end,state,key,mut w)
        }
        var tags = w[edge+2]
        if at == cap[1] {
            if w[edge+1] != source { return false }
        } else {
            state = w[edge]
            let n = w[state+1]
            if n == 0 || w[edge+3] != source || (n > 1 && w[edge+5] == source) { return false }
            tags = w[edge+4]; source = 1
        }
        while tags != 0 {
            cap[bits.ctz(tags)] = at
            tags = tags & (tags-1)
        }
    }
    true
}

// Reuse both queues and the generation array. Assertions still see the
// entire record, but no fresh starts or consumption past hi are permitted.
pub fn replay(r: Vec[i64], t: Bytes, begin: i64, end: i64, mut cap: Vec[i64], mut seen: Vec[i64], mut q: Vec[i64], mut next: Vec[i64]) {
    let lo = cap[0]; let hi = cap[1]
    let n = (r.len()-r[15])/6
    while seen.len() < n { seen.push(0) }
    for j in 0..n { seen[j] = 0 }
    for j in 2..cap.len() { cap[j] = -1 }
    q.clear()
    regex.enqueue(r,t,begin,lo,end,r[6],mut seen,mut cap,mut q)
    for at in lo..hi+1 {
        next.clear()
        var j = 0
        while j < q.len() {
            let pc = q[j]
            for k in 0..cap.len() { cap[k] = q[j+2+k] }
            if r[pc] == 25 {
                if at == hi { return }
            } else if at < hi && regex.holds(r,r[pc+1],t[at]) {
                regex.enqueue(r,t,begin,at+1,end,r[pc+2],mut seen,mut cap,mut next)
            }
            j += cap.len()+2
        }
        q.clear()
        for k in 0..next.len() { q.push(next[k]) }
    }
}
