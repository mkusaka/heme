use ucd

const MISS: i64 = -1152921504606846976
// A unit carries the byte offset in its high word. Malformed bytes are opaque.
pub fn decode_utf8_unit(b: Bytes, p: i64, end: i64) -> i64 {
    let a = b[p]
    if a < 128 { return a }
    let bad = 2147483648 + a
    if a < 194 || a > 244 { return bad }
    var n = 2
    if a >= 240 { n = 4 } else if a >= 224 { n = 3 }
    if p+n > end { return bad }
    var c = a & (127 >> n)
    for i in 1..n {
        let x = b[p+i]
        if x < 128 || x > 191 { return bad }
        c = c*64 + (x & 63)
    }
    if (n == 3 && c < 2048) || (n == 4 && c < 65536) || (c >= 55296 && c <= 57343) || c > 1114111 { return bad }
    c
}
pub fn width(c: i64) -> i64 {
    if c < 128 || c > 1114111 { return 1 }
    if c < 2048 { return 2 }
    if c < 65536 { return 3 }
    4
}
pub fn upper(c: i64) -> bool {
    if c < 128 { return c >= 65 && c <= 90 }
    ucd.uppercase(c) == 1
}
pub fn lower(c: i64) -> bool {
    if c < 128 { return c >= 97 && c <= 122 }
    ucd.lowercase(c) == 1
}
fn alnum(c: i64) -> bool {
    if c < 128 { return upper(c) || lower(c) || (c >= 48 && c <= 57) }
    ucd.alnum(c) == 1
}
fn ws(c: i64) -> bool {
    c == 32 || (c >= 9 && c <= 13) || c == 133 || c == 160 || c == 5760 || (c >= 8192 && c <= 8202) || c == 8232 || c == 8233 || c == 8239 || c == 8287 || c == 12288
}
pub fn fold_unit(c: i64) -> i64 {
    if c >= 128 { return ucd.fold(c) }
    if upper(c) { return c+32 }
    c
}
fn same(a: i64, b: i64, fold: bool) -> bool {
    a == b || (fold && fold_unit(a) == fold_unit(b))
}
fn code(h: Vec[i64], j: i64) -> i64 { h[j] & 4294967295 }
fn off(h: Vec[i64], j: i64) -> i64 { h[j] >> 32 }
fn boundary_bonus(h: Vec[i64], j: i64) -> i64 {
    if j == 0 { return 16 }
    let p = code(h,j-1)
    if p == 47 || p == 92 { return 10 }
    if p == 95 || p == 45 || p == 46 || p == 58 || p == 32 || p == 9 { return 8 }
    if lower(p) && upper(code(h,j)) { return 9 }
    0
}
// Store KMP failure links immediately after a long exact needle. They are
// independent of the record and reused for both scoring and painting.
pub fn prepare_anchor_slot(mut q: Vec[i64], a: i64, n: i64, fold: bool) {
    var k = 0
    q.push(0)
    for i in 1..n {
        while k > 0 && !same(q[a+i],q[a+k],fold) { k = q[a+n+k-1] }
        if same(q[a+i],q[a+k],fold) { k += 1 }
        q.push(k)
    }
}
fn run_unicode_kmp(q: Vec[i64], a: i64, n: i64, h: Vec[i64], fold: bool, word: bool) -> i64 {
    var k = 0
    let r = h.len()-1
    for j in 0..r {
        let x = code(h,j)
        while k > 0 && !same(x,q[a+k],fold) { k = q[a+n+k-1] }
        if same(x,q[a+k],fold) { k += 1 }
        if k == n {
            let start = j+1-n
            if !word || ((start == 0 || !alnum(code(h,start-1))) && (j+1 == r || !alnum(code(h,j+1)))) { return start }
            k = q[a+n+k-1]
        }
    }
    -1
}
// kind 1 exact, 2 prefix, 3 suffix, 4 whole, 5 word. Bit 3 marks a cached slot.
fn anchored(q: Vec[i64], a: i64, n: i64, h: Vec[i64], kind: i64, fold: bool, mut marks: Bytes) -> i64 {
    var l = 0
    var r = h.len()-1
    let head = kind == 2 || kind == 4
    let tail = kind == 3 || kind == 4
    if head && !ws(q[a]) { while l < r && ws(code(h,l)) { l += 1 } }
    if tail && !ws(q[a+n-1]) { while r > l && ws(code(h,r-1)) { r -= 1 } }
    if r-l < n || (kind == 4 && r-l != n) { return MISS }
    var j = l
    if tail { j = r-n }
    if kind >= 8 {
        j = run_unicode_kmp(q,a,n,h,fold,kind == 13)
        if j < 0 { return MISS }
    }
    while j+n <= r {
        var k = 0
        var diff = 0
        while k < n {
            let x = code(h,j+k)
            if q[a+k] != x {
                if !same(q[a+k],x,fold) { break }
                diff += 1
            }
            k += 1
        }
        if k == n && (kind != 5 || ((j == 0 || !alnum(code(h,j-1))) && (j+n == r || !alnum(code(h,j+n))))) {
            var s = 20-diff+boundary_bonus(h,j)
            if j == l && head { s = 36-diff }
            for i in 0..n {
                s += 28*width(q[a+i])
                if marks.len() > 0 { marks[j+i] = 1 }
            }
            return s
        }
        if head { break }
        j += 1
    }
    MISS
}
fn greedy_from(q: Vec[i64], a: i64, n: i64, h: Vec[i64], fold: bool, start: i64, paint: bool, mut marks: Bytes) -> i64 {
    var j = start
    var prev = start
    var s = 0
    for i in 0..n {
        let x = q[a+i]
        while j < h.len()-1 && !same(x,code(h,j),fold) { j += 1 }
        if j == h.len()-1 { return MISS }
        s += width(x)*28-12
        if x != code(h,j) { s -= 1 }
        if i == 0 { s += boundary_bonus(h,j) } else if prev == j { s += 12 } else { s += boundary_bonus(h,j)-2-(off(h,j)-off(h,prev)) }
        if paint { marks[j] = 1 }
        j += 1
        prev = j
    }
    s
}
fn dp_positions(q: Vec[i64], a: i64, n: i64, h: Vec[i64], fold: bool, mut marks: Bytes, exists: bool) -> i64 {
    var first = -1
    var last = -1
    var k = 0
    for j in 0..(h.len()-1) {
        let x = code(h,j)
        if k < n && same(q[a+k],x,fold) {
            if k == 0 { first = j }
            k += 1
            if k == n && exists { return 0 }
        }
        if k == n && same(q[a+n-1],x,fold) { last = j }
    }
    if last < 0 { return MISS }
    let w = last-first+1
    let trace = marks.len() > 0
    if n == 1 {
        var top = MISS
        var pos = first
        let base = width(q[a])*28-12
        for j in first..(last+1) {
            let y = code(h,j)
            if same(q[a],y,fold) {
                var s = base+boundary_bonus(h,j)
                if y != q[a] { s -= 1 }
                if s > top { top = s; pos = j }
            }
        }
        if trace { marks[pos] = 1 }
        return top
    }
    if n > 256 || (w > 4096 && n > 1) {
        var lo = last+1
        while k > 0 {
            lo -= 1
            if same(q[a+k-1],code(h,lo),fold) { k -= 1 }
        }
        let sf = greedy_from(q,a,n,h,fold,first,false,marks)
        if lo > first && greedy_from(q,a,n,h,fold,lo,false,marks) > sf { return greedy_from(q,a,n,h,fold,lo,trace,marks) }
        return greedy_from(q,a,n,h,fold,first,trace,marks)
    }
    var row: Vec[i64] = Vec.zeroed(w*2)
    var size = 0
    if trace { size = n*w }
    var parents: Vec[i64] = Vec.zeroed(size)
    var best = MISS
    var end = 0
    for i in 0..n {
        let x = q[a+i]
        let base = width(x)*28-12
        let dst = (i%2)*w
        let src = w-dst
        var run = MISS
        var pred = 0
        for c in 0..w {
            let j = first+c
            row[dst+c] = MISS
            // Affine gap: charge three for the first skipped byte, one thereafter.
            if i > 0 && c >= 2 {
                let step = off(h,j)-off(h,j-1)
                run -= step
                let enter = row[src+c-2]-step+1
                if enter >= run { run = enter; pred = c-2 }
            }
            let y = code(h,j)
            if c < i || !same(x,y,fold) { continue }
            var s = boundary_bonus(h,j)
            var from = c-1
            if i > 0 {
                let gap = run-3+s
                s = row[src+c-1]+12
                if gap > s { s = gap; from = pred }
                if s < -1000000000000 { continue }
            }
            s += base
            if x != y { s -= 1 }
            row[dst+c] = s
            if trace { parents[i*w+c] = from }
            if i == n-1 && s > best { best = s; end = c }
        }
    }
    if trace && best != MISS {
        var i = n
        while i > 0 {
            i -= 1
            marks[first+end] = 1
            end = parents[i*w+end]
        }
    }
    best
}
pub fn term_score(q: Vec[i64], a: i64, n: i64, h: Vec[i64], kind: i64, fold: bool, mut marks: Bytes, exists: bool) -> i64 {
    if n >= h.len() { return MISS }
    if kind == 0 { return dp_positions(q,a,n,h,fold,marks,exists) }
    anchored(q,a,n,h,kind,fold,marks)
}
