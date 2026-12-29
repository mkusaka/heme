// Whole-buffer plans. A negative result leaves execution to the full VM.
use types.{Cmd, Config, Pattern, append, assign, find, has}
use std.simd.{u8x16,u8x32}
use std.bits
use addr
use regex
use subst

pub fn fast_count_lines(data: Bytes, sep: i64) -> i64 {
    let n = data.len()
    if n == 0 { return 0 }
    let count = data.count_byte(sep)
    if data[n - 1] == sep { count } else { count + 1 }
}

fn plain(c: Cmd) -> bool {
    if c.re < 0 || c.nth > 1 || c.print != 0 || c.file >= 0 { return false }
    for i in 0..c.parts.len() {
        if c.parts[i] > 255 { return false }
    }
    true
}

fn literal(r: Vec[i64], sep: i64) -> bool {
    if r[21] == 0 || r[13] == 0 { return false }
    var pc = r[19]
    for j in 0..r[20] {
        if r[r[pc + 1] + 1] == sep { return false }
        pc = r[pc + 2]
    }
    true
}

fn analyze_fast_plan(code: Vec[Cmd], table: Vec[Pattern], cfg: Config) -> i64 {
    if cfg.unbuf != 0 { return -1 }
    if code.len() == 0 { return 0 }
    let first: Cmd = code[0]
    if code.len() == 1 {
        if first.a.kind == 0 && first.neg == 0 {
            if first.op == 112 && cfg.quiet != 0 { return 1 }
            if first.op == 121 && cfg.quiet == 0 { return 2 }
        }
        if first.op == 112 || first.op == 100 { return 3 }
    }
    if cfg.quiet != 0 { return -1 }
    if code.len() == 2 && first.op == 78 && first.a.kind == 0 && first.neg == 0 {
        let second: Cmd = code[1]
        if second.op == 115 && second.a.kind == 0 && second.neg == 0 && plain(second) {
            let p: Pattern = table[second.re]
            if p.code[21] != 0 && p.code[13] == cfg.sep + 1 && p.code[20] == 1 { return 4 }
        }
    }
    var chain = true
    for i in 0..code.len() {
        let c: Cmd = code[i]
        if !has("syd", c.op) || c.file >= 0 || c.print != 0 { return -1 }
        if (c.a.kind == 4 && c.a.n < 0) || (c.b.kind == 4 && c.b.n < 0) { return -1 }
        if c.op == 115 && c.re < 0 { return -1 }
        if c.op != 115 || c.a.kind != 0 || c.neg != 0 || c.global == 0 || !plain(c) { chain = false }
        if chain {
            let p: Pattern = table[c.re]
            if !literal(p.code, cfg.sep) { chain = false }
        }
    }
    if chain { 5 } else { 6 }
}

// SIMD first/last rejection; check full candidates and suppress overlaps.
fn replace_literal(c: Cmd, r: Vec[i64], data: Bytes, mut out: Bytes) {
    let m = r[20]
    var needle = Bytes.with_capacity(m)
    var pc = r[19]
    for i in 0..m {
        needle.push(r[r[pc+1]+1])
        pc = r[pc+2]
    }
    var repl = Bytes.with_capacity(c.parts.len())
    for i in 0..c.parts.len() { repl.push(c.parts[i]) }
    let first = u8x32.splat(needle[0])
    let last = u8x32.splat(needle[m-1])
    var base = 0
    var copied = 0
    while base+m <= data.len() {
        var mask = 0
        if base+m+31 <= data.len() {
            mask = u8x32.load(data,base).eq(first).bitmask() & u8x32.load(data,base+m-1).eq(last).bitmask()
        } else { mask = (1 << (data.len()-base-m+1))-1 }
        while mask != 0 {
            let at = base+bits.ctz(mask)
            mask = mask & (mask-1)
            if at < copied || !data.slice_eq(at,m,needle,0) { continue }
            append(mut out,data,copied,at)
            append(mut out,repl,0,repl.len())
            copied = at+m
        }
        base += 32
    }
    append(mut out,data,copied,data.len())
}

fn literal_chain(code: Vec[Cmd], table: Vec[Pattern], data: Bytes, mut out: Bytes) {
    if code.len() == 1 {
        let c: Cmd = code[0]
        let p: Pattern = table[c.re]
        replace_literal(c,p.code,data,mut out)
        return
    }
    var scratch = Bytes.new()
    append(mut out, data, 0, data.len())
    for i in 0..code.len() {
        let c: Cmd = code[i]
        let p: Pattern = table[c.re]
        var start = 0
        scratch.set_len(0)
        while start < out.len() {
            let a = regex.prefix(p.code, out, start, out.len())
            if a < 0 { break }
            append(mut scratch, out, start, a)
            for j in 0..c.parts.len() { scratch.push(c.parts[j]) }
            start = a + p.code[20]
        }
        if start > 0 {
            append(mut scratch, out, start, out.len())
            assign(mut out, scratch, 0, scratch.len())
        }
    }
}

fn pair_join(c: Cmd, data: Bytes, cfg: Config, mut out: Bytes) {
    var start = 0
    while start < data.len() {
        let mid = find(data, cfg.sep, start)
        if mid + 1 >= data.len() {
            if cfg.posix == 0 { append(mut out, data, start, data.len()) }
            break
        }
        append(mut out, data, start, mid)
        for j in 0..c.parts.len() { out.push(c.parts[j]) }
        let end = find(data, cfg.sep, mid + 1)
        append(mut out, data, mid + 1, end)
        if end < data.len() { out.push(cfg.sep) }
        start = end + 1
    }
}

// A pair of captured, nonempty byte runs around a disjoint pivot.
// Decode the expression tree once, not the script spelling.
fn run_class(r: Vec[i64], g: i64, id: i64) -> i64 {
    if r[g] != 14 || r[g+2] != id { return 0 }
    let q = r[g+1]
    if r[q] != 13 || r[q+2] != 1 || r[q+3] != -1 { return 0 }
    let n = r[q+1]
    if r[n] != 1 || r[n+2] > 127 || (r[n+5]&1) != 0 { return 0 }
    n
}
fn single(r: Vec[i64], n: i64) -> i64 {
    if r[n] != 1 || r[n+1] != r[n+2] || r[n+1] > 127 || (r[n+5]&1) != 0 { return -1 }
    r[n+1]
}
fn between(x: i64, lo: i64, hi: i64) -> bool { x >= lo && x <= hi }

fn swap_runs(c: Cmd, r: Vec[i64], t: Bytes, sep: i64, mut out: Bytes) -> bool {
    if c.a.kind != 0 || c.neg != 0 || c.global == 0 || c.nth > 1 || r[10] != 1 { return false }
    var seq = r[8]
    var tail = -1
    if r[seq] != 11 { return false }
    if r[2] == 3 {
        let g = r[seq+2]
        if r[g] != 14 || r[g+2] != 3 { return false }
        let alt = r[g+1]
        if r[alt] != 12 { return false }
        tail = single(r,r[alt+1])
        let end = r[alt+2]
        if tail < 0 || r[end] != 10 || r[end+1] != 36 || (r[end+5]&2) != 0 { return false }
        seq = r[seq+1]
        if r[seq] != 11 || c.parts.len() != 4 || c.parts[3] != 259 { return false }
    } else if r[2] != 2 || c.parts.len() != 3 { return false }
    if c.parts[0] != 258 || c.parts[1] > 255 || c.parts[2] != 257 { return false }
    let left = r[seq+1]
    if r[left] != 11 { return false }
    let x = run_class(r,r[left+1],1)
    let y = run_class(r,r[seq+2],2)
    let pivot = single(r,r[left+2])
    if x == 0 || y == 0 || pivot < 0 || pivot == sep { return false }
    let a = r[x+1]; let b = r[x+2]; let d = r[y+1]; let e = r[y+2]
    if between(sep,a,b) || between(sep,d,e) || between(pivot,a,b) || between(pivot,d,e) || between(tail,d,e) { return false }
    let replacement = c.parts[1]
    let n = t.len()
    out.set_len(n)
    var from = 0
    var copied = 0
    var floor = 0
    var scan = 0
    var mask = 0
    let key = u8x32.splat(pivot)
    while from < n {
        while mask == 0 && scan+32 <= n {
            mask = u8x32.load(t,scan).eq(key).bitmask()
            scan += 32
        }
        var p = -1
        if mask != 0 {
            p = scan-32+bits.ctz(mask)
            mask = mask & (mask-1)
            if p < from { continue }
        } else {
            if scan < from { scan = from }
            p = t.find_byte(pivot,scan)
        }
        if p < 0 || p+1 >= n { break }
        from = p+1
        var hi = from
        if hi+16 <= n {
            let v = u8x16.load(t,hi)
            hi += bits.ctz(~(v.ge(u8x16.splat(d)).bitmask() & v.le(u8x16.splat(e)).bitmask()))
        }
        if hi == from+16 || from+16 > n {
            while hi < n && between(t[hi],d,e) { hi += 1 }
        }
        if hi == from || (tail >= 0 && hi < n && t[hi] != sep && t[hi] != tail) { continue }
        var lo = p
        if p >= 16 {
            let v = u8x16.load(t,p-16)
            let m = v.ge(u8x16.splat(a)).bitmask() & v.le(u8x16.splat(b)).bitmask()
            lo -= bits.clz(((~m)<<48) | (1<<47))
            if lo < floor { lo = floor }
        }
        if lo == p-16 || p < 16 {
            while lo > floor && between(t[lo-1],a,b) { lo -= 1 }
        }
        if lo == p { continue }
        if copied+32 <= n && lo-copied <= 32 {
            u8x32.load(t,copied).store(out,copied)
        } else { out.copy_from(copied,t,copied,lo-copied) }
        let mid = lo+(hi-from)
        // A short store can overlap the next output span: it will be
        // overwritten by the next gap, next match or final tail copy.
        if hi+16 <= n && hi-from <= 16 && p-lo <= 16 {
            u8x16.load(t,from).store(out,lo)
            out[mid] = replacement
            u8x16.load(t,lo).store(out,mid+1)
        } else {
            out.copy_from(lo,t,from,hi-from)
            out[mid] = replacement
            out.copy_from(mid+1,t,lo,p-lo)
        }
        copied = hi
        floor = hi
        if tail >= 0 && hi < n { floor += 1 }
        from = floor
    }
    out.copy_from(copied,t,copied,n-copied)
    true
}

// The caller leaves a vector of spare room after the logical cursor.
fn put_span(mut out: Bytes, pos: i64, t: Bytes, a: i64, b: i64) -> i64 {
    let size = b-a
    if size <= 16 && a+16 <= t.len() {
        u8x16.load(t,a).store(out,pos)
    } else { out.copy_from(pos,t,a,size) }
    pos+size
}

// One unconditional substitution: stream the gaps and tagged spans without
// materializing records. A non-global command resumes after the separator.
fn tagged(c: Cmd, r: Vec[i64], t: Bytes, sep: i64, mut out: Bytes) -> bool {
    if c.a.kind != 0 || c.neg != 0 || c.nth > 1 { return false }
    var tags: Vec[i64] = Vec.zeroed(2+2*r[2])
    for i in 0..tags.len() { tags[i] = -1 }
    for i in 0..c.parts.len() {
        let v = c.parts[i]
        if v >= 512 || v > 256+r[2] { return false }
    }
    var edge = Bytes.new()
    let accept = regex.run_table(r,sep,mut edge,mut tags)
    if accept == 0 { return false }
    var bound: Vec[i64] = Vec.zeroed(accept+1)
    var low = 256
    var high = -1
    for x in 0..256 {
        if edge[x] != 0 {
            if low == 256 { low = x }
            high = x
        }
    }
    if high < 0 { return false }
    for x in low..high { if edge[x] == 0 { low = -1; break } }
    var from = 0
    var copied = 0
    var pos = 0
    out.set_len(t.len())
    var refs = 0
    for i in 0..c.parts.len() { if c.parts[i] >= 256 { refs += 1 } }
    // For a one-class self-loop, a SIMD membership mask encodes all
    // transitions in the block. Consume entire runs, including straddlers.
    let batch = accept == 1 && low >= 0 && edge[256+low] == 1
    var mask = 0
    var scan = 0
    while from < t.len() {
        var start = -1
        if batch {
            while mask == 0 && scan+32 <= t.len() {
                if scan < from { scan = from; continue }
                let v = u8x32.load(t,scan)
                mask = v.ge(u8x32.splat(low)).bitmask() & v.le(u8x32.splat(high)).bitmask()
                scan += 32
            }
            if mask != 0 {
                let bit = bits.ctz(mask)
                start = scan-32+bit
                let width = bits.ctz(~(mask>>bit))
                mask = mask & (-1<<(bit+width))
                var stop = start+width
                if stop == scan {
                    while stop < t.len() && edge[t[stop]] != 0 { stop += 1 }
                }
                if start < from { continue }
                bound[0] = start; bound[1] = stop
            } else if scan > from { from = scan }
        }
        if start < 0 { start = regex.run_span(edge,accept,t,from,low,high,mut bound) }
        if start < 0 { break }
        let need = pos+(start-copied)+refs*(bound[accept]-start)+c.parts.len()+16
        if need > out.len() {
            out.reserve(need-out.len()+65536)
            out.set_len(need+65536)
        }
        pos = put_span(mut out,pos,t,copied,start)
        for i in 0..c.parts.len() {
            let v = c.parts[i]
            if v < 256 { out[pos] = v; pos += 1 } else {
                let k = 2*(v-256)
                pos = put_span(mut out,pos,t,bound[tags[k]],bound[tags[k+1]])
            }
        }
        copied = bound[accept]
        from = copied
        if c.global == 0 { from = find(t,sep,from)+1 }
    }
    out.set_len(pos)
    append(mut out,t,copied,t.len())
    true
}

// Quiet scripts guarded by a mandatory literal prefix can skip whole
// records. Don't skip line counts observable inside the guarded block.
pub fn gate(code: Vec[Cmd], table: Vec[Pattern], cfg: Config) -> i64 {
    if cfg.quiet == 0 || cfg.unbuf != 0 || code.len() == 0 { return -1 }
    let c: Cmd = code[0]
    if c.neg != 0 || c.a.kind != 4 || c.a.n < 0 || c.b.kind != 0 { return -1 }
    if c.op == 123 && c.target == code.len() {
        for i in 1..code.len() {
            let k: Cmd = code[i]
            if k.a.kind != 0 || k.op == 61 { return -1 }
        }
    } else if c.op != 112 || code.len() != 1 { return -1 }
    let p: Pattern = table[c.a.n]
    if p.code[13] == 0 || p.code[20] < 2 || p.code[12] == 2 { return -1 }
    c.a.n
}

pub fn candidate(table: Vec[Pattern], id: i64, data: Bytes, sep: i64, begin: i64) -> i64 {
    let p: Pattern = table[id]
    // Screening only: the address engine checks the full expression.
    let r = p.code
    let first = u8x32.splat(r[13]-1)
    let second = u8x32.splat(r[r[r[r[19]+2]+1]+1])
    var at = begin
    while at+33 <= data.len() {
        let mask = u8x32.load(data,at).eq(first).bitmask() & u8x32.load(data,at+1).eq(second).bitmask()
        if mask != 0 { at += bits.ctz(mask); break }
        at += 32
    }
    if at+33 > data.len() {
        at = regex.prefix(r,data,at,data.len())
        if at < 0 { return data.len() }
    }
    while at > begin && data[at-1] != sep { at -= 1 }
    at
}

fn pipeline(code: Vec[Cmd], table: Vec[Pattern], data: Bytes, cfg: Config, mut out: Bytes) {
    var ps = Bytes.new()
    var scratch = Bytes.new()
    var ranges: Vec[i64] = Vec.zeroed(code.len()*2)
    var last = -1
    var line = 0
    var begin = 0
    var edges: Vec[i64] = Vec.zeroed(1024)
    let id = gate(code,table,cfg)
    while begin < data.len() {
        if id >= 0 {
            begin = candidate(table,id,data,cfg.sep,begin)
            if begin == data.len() { break }
        }
        let end = find(data, cfg.sep, begin)
        line += 1
        assign(mut ps, data, begin, end)
        var emit = cfg.quiet == 0
        for i in 0..code.len() {
            let c: Cmd = code[i]
            if addr.matches(mut edges, c, line, end + 1 >= data.len(), ps, table, mut last, mut ranges, i) == 0 { continue }
            if c.op == 100 {
                emit = false
                break
            }
            if c.op == 112 {
                append(mut out, ps, 0, ps.len())
                if emit || end < data.len() { out.push(cfg.sep) }
            } else if c.op == 121 {
                for j in 0..ps.len() { ps[j] = c.text[ps[j]] }
            } else {
                var p: Pattern = table[c.re]
                subst.apply(c,mut p,mut ps,mut scratch)
            }
        }
        if emit {
            append(mut out, ps, 0, ps.len())
            if end < data.len() { out.push(cfg.sep) }
        }
        begin = end + 1
    }
}

pub fn run_fast_plan(code: Vec[Cmd], table: Vec[Pattern], data: Bytes, cfg: Config, mut out: Bytes) -> bool {
    let plan = analyze_fast_plan(code, table, cfg)
    if plan < 0 { return false }
    out.reserve(data.len())
    if plan == 6 && code.len() == 1 {
        let c: Cmd = code[0]
        if c.op == 115 {
            var p: Pattern = table[c.re]
            if swap_runs(c,p.code,data,cfg.sep,mut out) { return true }
            if tagged(c,p.code,data,cfg.sep,mut out) { return true }
            if c.a.kind == 0 && c.neg == 0 {
                subst.stream(c,mut p,data,cfg.sep,mut out)
                return true
            }
        }
    }
    if plan == 0 || plan == 1 {
        if plan == 1 || cfg.quiet == 0 { append(mut out, data, 0, data.len()) }
    } else if plan == 2 {
        let c: Cmd = code[0]
        for j in 0..data.len() {
            let x = data[j]
            if x == cfg.sep { out.push(x) } else { out.push(c.text[x]) }
        }
    } else if plan == 4 { pair_join(code[1], data, cfg, mut out) }
    else if plan == 5 { literal_chain(code, table, data, mut out) }
    else { pipeline(code, table, data, cfg, mut out) }
    true
}
