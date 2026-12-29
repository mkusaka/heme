use std.simd.{u8x32}
use std.math
use std.str
use filter

// Consume a prefix of LF records. Only commit complete rows; the general
// scanner resumes at the start of the first exceptional or partial row.
// Keep raw quotes exactly when the writer would have to put them back.
fn emit(mut out: Bytes,b: Bytes,a: i64,z: i64) {
    let at = out.len()
    out.reserve(z-a)
    out.set_len(at+(z-a))
    out.copy_from(at,b,a,z-a)
}
// Up to 15 digits: both operands of the single division are exact f64.
fn accumulate(mut m: Vec[f64],b: Bytes,a: i64,z: i64) {
    if z-a <= 15 {
        var v = 0
        var scale = 1
        var i = a
        while i < z && b[i] >= 48 && b[i] <= 57 { v = v*10+b[i]-48; i += 1 }
        if i < z && b[i] == 46 {
            i += 1
            while i < z && b[i] >= 48 && b[i] <= 57 { v = v*10+b[i]-48; scale *= 10; i += 1 }
        }
        if i == z && z > a && (z-a > 1 || b[a] != 46) {
            filter.add_f64(m,(v as f64)/(scale as f64)); return
        }
    }
    if filter.numeric(b,a,z) { filter.add_f64(m,str.parse_f64_or(b.slice_str(a,z-a),0.0)) }
}
fn select_row(mut out: Bytes,b: Bytes,cols: Vec[i64],ends: Vec[i64],n: i64,d: i64,q: i64) {
    var size = cols.len()
    for j in 0..cols.len() {
        let k = cols[j]*2
        if k < n { size += ends[k+1]-ends[k] }
    }
    if size == 1 { out.push(q); out.push(q); out.push(10); return }
    var at = out.len()
    out.reserve(size+32); out.set_len(at+size+32)
    for j in 0..cols.len() {
        let k = cols[j]*2
        if k < n {
            let start = ends[k]
            let len = ends[k+1]-start
            if len <= 32 { u8x32.load(b,start).store(out,at) } else { out.copy_from(at,b,start,len) }
            at += len
        }
        out[at] = d; at += 1
    }
    out[at-1] = 10; out.set_len(at)
}
// Plain equality: no decoding or rewriting, keep only the requested span.
// Bound both field length and count conservatively by the line length.
fn plain(b: Bytes,mut p: i64,mut line: i64,d: i64,q: i64,cap: i64,target: i64,w: Bytes,mut out: Bytes) {
    var base = p
    var start = p
    var col = 0
    var matched = false
    while base+32 <= b.len() {
        let x = u8x32.load(b,base)
        if x.eq(u8x32.splat(q)).any() || x.eq(u8x32.splat(13)).any() { return }
        var mask = x.eq(u8x32.splat(d)).bitmask() | x.eq(u8x32.splat(10)).bitmask()
        while mask != 0 {
            let i = base+math.ctz(mask)
            mask = mask & (mask-1)
            if col == target { matched = i-start == w.len() && b.slice_eq(start,w.len(),w,0) }
            start = i+1
            if b[i] == d { col += 1; continue }
            if i-p > cap || i-p > 65535 { return }
            if matched || (col < target && w.len() == 0) { emit(out,b,p,start) }
            p = start; line += 1; col = 0; matched = false
        }
        base += 32
    }
}
// Only compare at candidate starts that leave room for the full needle.
fn contains(b: Bytes,start: i64,z: i64,w: Bytes) -> bool {
    var a = start
    if w.len() == 0 { return true }
    let stop = z-w.len()+1
    while a+32 <= stop {
        var mask = u8x32.load(b,a).eq(u8x32.splat(w[0])).bitmask()
        while mask != 0 {
            if b.slice_eq(a+math.ctz(mask),w.len(),w,0) { return true }
            mask = mask & (mask-1)
        }
        a += 32
    }
    while a < stop {
        if b[a] == w[0] && b.slice_eq(a,w.len(),w,0) { return true }
        a += 1
    }
    false
}
fn write_match(mut out: Bytes,b: Bytes,ends: Vec[i64],n: i64,d: i64,q: i64) {
    if n == 2 && ends[0] == ends[1] { out.push(q); out.push(q); out.push(10); return }
    for j in 0..n/2 {
        if j > 0 { out.push(d) }
        emit(out,b,ends[j*2],ends[j*2+1])
    }
    out.push(10)
}
pub fn prefix(b: Bytes,mut p: i64,mut line: i64,o: Vec[i64],cols: Vec[i64],w: Bytes,mut m: Vec[f64],mut out: Bytes,mode: i64) {
    let d = o[0]
    let q = o[1]
    let limit = o[3]
    if mode == 1 { plain(b,mut p,mut line,d,q,limit,cols[0],w,out); return }
    // Doubling a quote cannot change a substring free of quotes.
    if mode == 4 && w.find_byte(q,0) >= 0 { return }
    if b.find_byte(13,p) >= 0 { return }
    var ends: Vec[i64] = Vec.zeroed(512)
    let target = cols[0]*2
    var base = p
    var a = p
    var n = 0
    var inside = false
    var wrap = false
    var skip = -1
    // Keep a full vector readable for the overlapping select stores.
    while base+64 <= b.len() {
        let x = u8x32.load(b,base)
        var mask = x.eq(u8x32.splat(d)).bitmask() | x.eq(u8x32.splat(10)).bitmask()
        mask = mask | x.eq(u8x32.splat(q)).bitmask()
        while mask != 0 {
            let i = base+math.ctz(mask)
            mask = mask & (mask-1)
            let c = b[i]
            if c == q {
                if i == skip { continue }
                if !inside {
                    if i != a { return }
                    inside = true
                } else {
                    if i+1 >= b.len() { return }
                    let next = b[i+1]
                    if next == q { wrap = true; skip = i+1 }
                    else if next == d || next == 10 { inside = false }
                    else { return }
                }
                continue
            }
            if inside {
                if c == 10 { return }
                wrap = true; continue
            }
            if n >= ends.len() || i-a > limit { return }
            var lo = a
            var hi = i
            if !wrap && b[a] == q { lo += 1; hi -= 1 }
            ends[n] = lo; ends[n+1] = hi
            n += 2; a = i+1; wrap = false
            if c == d { continue }
            if mode == 2 {
                if target < n {
                    let start = ends[target]
                    let end = ends[target+1]
                    if start < end && b[start] == q { return }
                    accumulate(m,b,start,end)
                }
            } else if mode == 4 {
                if target >= n || i == p {
                    if w.len() == 0 {
                        if i == p { out.push(10) } else { write_match(out,b,ends,n,d,q) }
                    }
                } else if contains(b,ends[target],ends[target+1],w) {
                    write_match(out,b,ends,n,d,q)
                }
            } else { select_row(out,b,cols,ends,n,d,q) }
            p = a; line += 1; n = 0
        }
        base += 32
    }
}
