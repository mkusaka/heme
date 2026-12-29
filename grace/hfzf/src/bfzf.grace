use std.str
use std.bits
use std.sys
use std.fs
use fuzzy
use fuzzy_query
use complete
use argv

fn usage() -> i64 {
    eprintln("hfzf: bad arguments; see hfzf --help")
    2
}
fn help() {
    println("hfzf - a non-interactive fuzzy filter for candidate lines\n")
    println("Usage: hfzf [OPTIONS] [QUERY] [FILE]\n")
    println("Arguments:\n  [ARG]...  optional QUERY followed by optional FILE\n")
    println("Options:")
    complete.options()
    println("")
    println("Built-ins and shorthands:")
    println("  +i                         compare with case (shorthand for --case-sensitive)")
    println("      --completions <SHELL>  print shell completions (bash, zsh, or fish)\n")
    println("Worker threads (-j/--threads) accept 1..=8 (default 8).")
    println("Exit 0 on match, 1 on no match, 2 on a usage, input, or file error.")
}
pub fn count_opt(s: str) -> i64 {
    let n = str.len(s)
    if n == 0 { return -1 }
    var p = 0
    while p < n && str.byte_at(s,p) == 48 { p += 1 }
    if n-p > 20 || (n-p == 20 && str.cmp(str.slice(s,p,n),"18446744073709551615") > 0) { return -1 }
    var v = 0
    for i in p..n {
        let d = str.byte_at(s,i)-48
        if d < 0 || d > 9 { return -1 }
        if v <= 922337203685477579 { v = v*10+d } else { v = 9223372036854775807 }
    }
    v
}
// Hits occupy four consecutive slots: score, offset, match length, raw length.
fn hit_worse(h: Vec[i64], x: i64, y: i64) -> bool {
    if h[x] != h[y] { return h[x] < h[y] }
    if h[x+2] != h[y+2] { return h[x+2] > h[y+2] }
    h[x+1] > h[y+1]
}
fn swap_hits(mut h: Vec[i64], x: i64, y: i64) {
    for k in 0..4 { let tmp = h[x+k]; h[x+k] = h[y+k]; h[y+k] = tmp }
}
fn sift_down(mut h: Vec[i64], n: i64) {
    var p = 0
    while 2*p+4 < n {
        var c = 2*p+4
        if c+4 < n && hit_worse(h,c+4,c) { c += 4 }
        if !hit_worse(h,c,p) { break }
        swap_hits(h,c,p); p = c
    }
}
fn push_top_k(mut h: Vec[i64], limit: i64, ranked: bool, score: i64, start: i64, len: i64, raw: i64) {
    var c = h.len()
    if c/4 >= limit {
        if score < h[0] || (score == h[0] && len >= h[2]) { return }
        h[0] = score; h[1] = start; h[2] = len; h[3] = raw
        sift_down(h,c); return
    }
    h.push(score); h.push(start); h.push(len); h.push(raw)
    if ranked {
        while c > 0 {
            let p = ((c-4)/8)*4
            if !hit_worse(h,c,p) { break }
            swap_hits(h,c,p); c = p
        }
    }
}
fn paint(mut out: Bytes, b: Bytes, start: i64, end: i64, marks: Bytes) {
    var on = false
    var p = start
    var j = 0
    while p < end {
        let hit = j < marks.len() && marks[j] == 1
        if hit != on {
            out.push(27)
            if hit { out.push_str("[1;32m") } else { out.push_str("[0m") }
            on = hit
        }
        let w = fuzzy.width(fuzzy.decode_utf8_unit(b,p,end))
        for k in 0..w { out.push(b[p+k]) }
        p += w; j += 1
    }
    if on { out.push(27); out.push_str("[0m") }
}
// For one short ASCII fuzzy term, bit i says the first i letters
// have already been seen in order. A byte can advance only one step.
fn compile_mask(q: Vec[i64], mut mask: Vec[i64]) -> i64 {
    if q.len() < 6 || q.len() > 67 || q[1] != 0 || q[2] != 0 || q[4]+5 != q.len() { return 0 }
    for i in 0..q[4] {
        let c = q[i+5]
        if c >= 128 { return 0 }
        let bit = 1 << i
        mask[c] = mask[c] | bit
        let x = c | 32
        if q[3] == 1 && x >= 97 && x <= 122 { mask[c ^ 32] = mask[c ^ 32] | bit }
    }
    // Long s and Kelvin sign are the only non-ASCII folds into ASCII.
    // Defer to scalar matching on their lead bytes.
    if q[3] == 1 && mask[115] != 0 { mask[197] = -1 }
    if q[3] == 1 && mask[107] != 0 { mask[226] = -1 }
    1 << q[4]
}
// Only called on a bounded record and the full 256-entry byte table.
fn byte_at(b: Bytes, j: i64) -> i64 requires j >= 0 && j < b.len() { b[j] }
fn known(v: Vec[i64], c: i64) -> i64 requires c >= 0 && c < v.len() { v[c] }
fn store(mut v: Vec[i64], i: i64, x: i64) requires i >= 0 && i < v.len() { v[i] = x }
// Sparse version of dp_positions for score-only ASCII needles. Iterate
// matching columns backwards so one input byte cannot match twice.
// Each column holds the last end, its score, and max(score + end).
fn sparse_score(b: Bytes, start: i64, end: i64, q: Vec[i64], mask: Vec[i64], mut row: Vec[i64]) -> i64 {
    let n = q[4]
    var reached = 0
    var best = -1152921504606846976
    for j in start..end {
        let c = byte_at(b,j)
        // mask only has bits 0..n-1; i*3+2 fits the 62-column scratch row.
        let next = 1 << reached
        var columns = known(mask,c) & (next | (next-1))
        if columns == 0 { continue }
        var bonus = 16
        if j != start {
            let prev = byte_at(b,j-1)
            bonus = 0
            if prev == 47 || prev == 92 { bonus = 10 }
            else if prev == 95 || prev == 45 || prev == 46 || prev == 58 || prev == 32 || prev == 9 { bonus = 8 }
            else if c >= 65 && c <= 90 {
                if prev >= 128 { return -1 }
                if prev >= 97 && prev <= 122 { bonus = 9 }
            }
        }
        while columns != 0 {
            let i = 63-bits.clz(columns)
            columns = columns ^ (1 << i)
            let t = i*3
            var s = bonus
            if i > 0 {
                s = known(row,t-1)-j-2+bonus
                if known(row,t-3) == j && known(row,t-2)+12 > s { s = known(row,t-2)+12 }
            }
            s += 16
            if c != known(q,i+5) { s -= 1 }
            store(row,t,j+1); store(row,t+1,s)
            if i == reached || known(row,t+2) < s+j+1 { store(row,t+2,s+j+1) }
            if i == reached { reached += 1 }
            if i+1 == n && s > best { best = s }
        }
    }
    best
}
// Mixed queries: 256 byte masks per term, then a direct-mapped cache
// of non-ASCII scalar -> mask. Collisions only force a recomputation.
const MISS: i64 = -1152921504606846976
fn compile_terms(q: Vec[i64], mut tab: Vec[i64], mut keys: Vec[i64]) -> bool {
    var t = 0
    while t < q.len() {
        let n = q[t+4]
        if n > 62 || t > 512 || (q[t+1] != 0 && !(q[t+1] == 1 && q[t+2] == 1)) { return false }
        t += 5+n
    }
    t = 0
    while t < q.len() {
        let base = tab.len()
        for j in 0..768 { tab.push(0) }
        let fold = q[t+3] == 1
        var wide = false
        for i in 0..q[t+4] {
            var c = q[t+5+i]
            if c > 1114111 { return false }
            if fold { c = fuzzy.fold_unit(c) }
            keys.push(c)
            if c >= 128 { wide = true; continue }
            tab[base+c] = tab[base+c] | (1 << i)
            if fold && c >= 97 && c <= 122 { tab[base+c-32] = tab[base+c] }
        }
        // Only long s and Kelvin can fold to an ASCII query scalar.
        if wide { for j in 194..245 { tab[base+j] = -1 } }
        if fold && tab[base+115] != 0 { tab[base+197] = -1 }
        if fold && tab[base+107] != 0 { tab[base+226] = -1 }
        t += 5+q[t+4]
    }
    t > 0
}
fn scalar_mask(mut tab: Vec[i64], base: i64, c: i64, keys: Vec[i64], a: i64, n: i64, fold: bool) -> i64 {
    let slot = base+256+(c & 255)
    if tab[slot] == c { return tab[slot+256] }
    var x = c
    if fold { x = fuzzy.fold_unit(c) }
    var mask = 0
    for i in 0..n { if keys[a+i] == x { mask = mask | (1 << i) } }
    tab[slot] = c; tab[slot+256] = mask
    mask
}
fn mixed_bonus(b: Bytes, start: i64, j: i64, c: i64) -> i64 {
    if j == start { return 16 }
    let p = b[j-1]
    if p == 47 || p == 92 { return 10 }
    if p == 95 || p == 45 || p == 46 || p == 58 || p == 32 || p == 9 { return 8 }
    if c < 128 && (c < 65 || c > 90) { return 0 }
    if c >= 128 && !fuzzy.upper(c) { return 0 }
    if p < 128 { if p >= 97 && p <= 122 { return 9 }; return 0 }
    var k = j-1
    while k > start && j-k < 4 && (b[k] & 192) == 128 { k -= 1 }
    let prev = fuzzy.decode_utf8_unit(b,k,j)
    if k+fuzzy.width(prev) == j && fuzzy.lower(prev) { return 9 }
    0
}
// Same affine recurrence as sparse_score, but offsets are byte ends,
// and the reward uses the width of the original query scalar.
fn mixed_term(b: Bytes, start: i64, end: i64, q: Vec[i64], t: i64, mut tab: Vec[i64], base: i64, keys: Vec[i64], a: i64, mut row: Vec[i64], need: bool) -> i64 {
    let n = q[t+4]
    let exact = q[t+1] == 1
    let goal = 1 << n
    var state = 1
    var best = MISS
    var reached = 0
    var j = start
    while j < end {
        var c = byte_at(b,j)
        var columns = known(tab,base+c)
        var after = j+1
        if columns < 0 {
            c = fuzzy.decode_utf8_unit(b,j,end)
            after = j+fuzzy.width(c)
            columns = scalar_mask(tab,base,c,keys,a,n,q[t+3] == 1)
        }
        if !need {
            let advance = (state & columns) << 1
            if exact { state = 1 | advance } else { state = state | advance }
            if (state & goal) != 0 { return 0 }
        } else {
            let next = 1 << reached
            columns = columns & (next | (next-1))
            if columns != 0 {
                let bonus = mixed_bonus(b,start,j,c)
                while columns != 0 {
                    let i = 63-bits.clz(columns)
                    columns = columns ^ (1 << i)
                    let r = i*3
                    var s = bonus
                    if i > 0 {
                        s = known(row,r-1)-j-2+bonus
                        if known(row,r-3) == j && known(row,r-2)+12 > s { s = known(row,r-2)+12 }
                    }
                    let x = q[t+5+i]
                    s += fuzzy.width(x)*28-12
                    if c != x { s -= 1 }
                    store(row,r,after); store(row,r+1,s)
                    if i == reached || known(row,r+2) < s+after { store(row,r+2,s+after) }
                    if i == reached { reached += 1 }
                    if i+1 == n && s > best { best = s }
                }
            }
        }
        j = after
    }
    best
}
fn mixed_score(b: Bytes, start: i64, end: i64, q: Vec[i64], mut tab: Vec[i64], keys: Vec[i64], mut row: Vec[i64], need: bool) -> i64 {
    var t = 0
    var a = 0
    var base = 0
    var total = 0
    while t < q.len() {
        let group = q[t]
        var win = false
        while t < q.len() && q[t] == group {
            if !win {
                let neg = q[t+2] == 1
                let s = mixed_term(b,start,end,q,t,tab,base,keys,a,row,need && !neg)
                if neg { win = s == MISS } else if s != MISS { win = true; total += s }
            }
            a += q[t+4]; t += 5+q[t+4]; base += 768
        }
        if !win { return MISS }
    }
    total
}
// A required prefix can reject before allocating the Unicode record.
// Leave whitespace trimming, non-ASCII and OR groups to the full matcher.
fn required_prefix(q: Vec[i64]) -> i64 {
    if q.len() == 0 || q[1] != 2 || q[2] != 0 { return 0 }
    let n = q[4]
    if n+5 < q.len() && q[n+5] == q[0] { return 0 }
    for i in 0..n { if q[i+5] >= 128 { return 0 } }
    n
}
fn possible_prefix(b: Bytes, p: i64, end: i64, q: Vec[i64], n: i64) -> bool {
    if end-p < n { return false }
    if b[p] <= 32 { return true }
    for i in 0..n {
        let c = b[p+i]
        if c >= 128 { return true }
        if (c | 32) != (q[5+i] | 32) { return false }
    }
    true
}
fn required_suffix(q: Vec[i64]) -> i64 {
    var t = 0
    var prev = 0
    while t < q.len() {
        let n = q[t+4]
        var next = t+5+n
        if q[t+1] >= 8 { next += n }
        if q[t+1] == 3 && q[t+2] == 0 && q[t] != prev && (next == q.len() || q[t] != q[next]) {
            for i in 0..n { if q[t+5+i] >= 128 { return -1 } }
            return t
        }
        prev = q[t]; t = next
    }
    -1
}
fn possible_suffix(b: Bytes, p: i64, end: i64, q: Vec[i64], t: i64) -> bool {
    let n = q[t+4]
    if end-p < n { return false }
    if b[end-1] <= 32 { return true }
    for i in 0..n {
        let c = b[end-1-i]
        if c >= 128 { return true }
        if (c | 32) != (q[t+4+n-i] | 32) { return false }
    }
    true
}
fn emit_raw(mut out: Bytes, b: Bytes, start: i64, n: i64, term: i64) {
    let at = out.len()
    out.reserve(n+1)
    out.set_len(at+n+1)
    if n > 0 { out.copy_from(at,b,start,n) }
    out[at+n] = term
}
pub fn filter_text(b: Bytes, q: Vec[i64], limit: i64, sort: bool, score: bool, color: bool, sep: i64, term: i64, mut out: Bytes) -> i64 {
    var hits: Vec[i64] = Vec.new()
    var empty = Bytes.new()
    let ranked = sort && q.len() > 0
    var mask: Vec[i64] = Vec.zeroed(256)
    var goal = compile_mask(q,mask)
    if sep == 10 && mask[13] != 0 { goal = 0 }
    mask[sep] = -1
    var tab: Vec[i64] = Vec.new()
    var keys: Vec[i64] = Vec.new()
    let mixed = goal == 0 && compile_terms(q,tab,keys)
    let prefix = required_prefix(q)
    let suffix = required_suffix(q)
    var row: Vec[i64] = Vec.zeroed(186)
    let direct = !ranked && !color && !score
    var written = 0
    var p = 0
    while p < b.len() {
        var e = p
        var result = -1
        if goal != 0 {
            // Stop on the separator or an exceptional Unicode lead byte.
            var state = 1
            while e < b.len() {
                let byte = byte_at(b,e)
                let bits = known(mask,byte)
                if bits < 0 { break }
                state = state | ((state & bits) << 1)
                e += 1
            }
            if e == b.len() || b[e] == sep {
                result = state & goal
                if result == 0 { p = e+1; continue }
            }
        }
        if result < 0 {
            e = b.find_byte(sep,e)
            if e < 0 { e = b.len() }
        }
        var m = e
        if sep == 10 && e < b.len() && e > p && b[e-1] == 13 { m -= 1 }
        if prefix != 0 && !possible_prefix(b,p,m,q,prefix) { p = e+1; continue }
        if suffix >= 0 && !possible_suffix(b,p,m,q,suffix) { p = e+1; continue }
        var s = 0
        var matched = false
        if goal != 0 {
            matched = result > 0 && !ranked && !score
            if result > 0 && !matched && m-p <= 4096 {
                s = sparse_score(b,p,m,q,mask,row)
                matched = s != -1
            }
        }
        if mixed && m-p <= 4096 {
            s = mixed_score(b,p,m,q,tab,keys,row,ranked || score)
        } else if !matched { s = fuzzy_query.score_compiled(q,b,p,m,ranked || score,empty) }
        if s != -1152921504606846976 {
            if limit == 0 { return 0 }
            if direct {
                emit_raw(out,b,p,e-p,term)
                written += 1
                if written >= limit { return 0 }
                p = e+1; continue
            }
            push_top_k(hits,limit,ranked,s,p,m-p,e-p)
            if !ranked && hits.len()/4 >= limit { break }
        }
        p = e+1
    }
    if written > 0 { return 0 }
    if hits.len() == 0 { return 1 }
    if ranked {
        var n = hits.len()
        while n > 4 {
            n -= 4; swap_hits(hits,0,n); sift_down(hits,n)
        }
    }
    var t = 0
    while t < hits.len() {
        let start = hits[t+1]
        let end = start+hits[t+3]
        if score { out.push_str(str.from_i64(hits[t])); out.push(9) }
        if color && q.len() > 0 {
            var marks = Bytes.zeroed(end-start)
            let ignored = fuzzy_query.score_compiled(q,b,start,start+hits[t+2],true,marks)
            paint(out,b,start,end,marks)
            out.push(term)
        } else { emit_raw(out,b,start,end-start,term) }
        t += 4
    }
    0
}
fn run_options(b: Bytes, query: str, mode: i64, exact: bool, limit: i64, sort: bool, score: bool, color: bool, sep: i64, term: i64) -> i64 with fs.Write {
    let q = fuzzy_query.parse_query_groups(query,exact,mode)
    var out = Bytes.new()
    let status = filter_text(b,q,limit,sort,score,color,sep,term,out)
    if out.len() > 0 && !fs.write_bytes("/dev/stdout",out) { eprintln("hfzf: <stdout>: I/O error"); return 2 }
    status
}
pub fn parse_raw_args_from(words: StrVec, mut values: StrVec, mut options: Vec[i64]) -> i64 {
    let task = argv.prescan(words)
    if task != 0 { return task }
    var workers = 8
    var bad_color = false
    var literal_file = false
    var mode = 0
    var exact = false
    var sort = true
    var score = false
    var color = false
    var sep = 10
    var term = 10
    var limit = 9223372036854775807
    var literal = false
    var pos = StrVec.new()
    var queries = StrVec.new()
    var i = 1
    while i < words.len() {
        let w = words.get(i)
        i += 1
        if literal { pos.push(w); literal_file = true; continue }
        if w == "--" { literal = true; continue }
        if w == "+i" || w == "--case-sensitive" { mode = 2; continue }
        if w == "--ignore-case" { mode = 1; continue }
        if w == "--exact" { exact = true; continue }
        if w == "--no-sort" { sort = false; continue }
        if w == "--score" { score = true; continue }
        if w == "--highlight" { color = true; continue }
        if w == "--read0" { sep = 0; continue }
        if w == "--print0" { term = 0; continue }
        let n = str.len(w)
        if n < 2 || str.byte_at(w,0) != 45 { pos.push(w); continue }
        var k = 1
        var opt = 0
        if str.byte_at(w,1) == 45 {
            while k < n && str.byte_at(w,k) != 61 { k += 1 }
            let name = str.slice(w,0,k)
            if name == "--filter" || name == "--query" { opt = 102 } else if name == "--limit" { opt = 108 } else if name == "--threads" { opt = 106 } else if name == "--color" { opt = 99 } else { return -2 }
        } else {
            while k < n {
                let c = str.byte_at(w,k)
                k += 1
                if c == 105 { mode = 1 } else if c == 102 || c == 106 { opt = c; break } else { return -2 }
            }
            if opt == 0 { continue }
        }
        var args = StrVec.new()
        if k < n {
            // Only long options consume the '=' delimiter. Short options
            // take the entire suffix verbatim, including a leading '='.
            if str.byte_at(w,1) == 45 { k += 1 }
            args.push(str.slice(w,k,n))
        } else {
            if i >= words.len() { return -2 }
            args.push(words.get(i)); i += 1
        }
        let value = args.get(0)
        if opt == 102 { queries.push(value) } else if opt == 99 {
            bad_color = value != "always" && value != "never"
            color = value == "always"
        } else {
            let v = count_opt(value)
            if v < 0 { return -2 }
            if opt == 108 { limit = v } else { workers = v }
        }
    }
    if bad_color || workers < 1 || workers > 8 { return -2 }
    var file = 0
    if queries.len() == 0 {
        if pos.len() > 0 { queries.push(pos.get(0)); file = 1 } else { queries.push("") }
    }
    if pos.len() > file+1 { return -2 }
    values.push(queries.get(queries.len()-1))
    if pos.len() > file && (pos.get(file) != "-" || literal_file) { values.push(pos.get(file)) }
    options.push(mode); options.push(limit); options.push(sep); options.push(term)
    var flags = 0
    if exact { flags += 1 }
    if sort { flags += 2 }
    if score { flags += 4 }
    if color { flags += 8 }
    options.push(flags)
    0
}
pub fn exec_raw_words() -> i64 with fs.Read + fs.Write {
    var words = StrVec.new()
    for i in 0..sys.argc() { words.push(sys.arg(i)) }
    var values = StrVec.new()
    var options: Vec[i64] = Vec.new()
    let task = parse_raw_args_from(words,values,options)
    if task == -1 { return 2 }
    if task == -2 { return usage() }
    if task == 1 { help(); return 0 }
    if task == 2 { println("hfzf 0.1.0"); return 0 }
    if task >= 3 {
        if task == 3 { complete.script("bash") } else if task == 4 { complete.script("zsh") } else { complete.script("fish") }
        return 0
    }
    let query = values.get(0)
    let mode = options[0]
    let limit = options[1]
    let sep = options[2]
    let term = options[3]
    let exact = (options[4] & 1) != 0
    let sort = (options[4] & 2) != 0
    let score = (options[4] & 4) != 0
    let color = (options[4] & 8) != 0
    if values.len() > 1 {
        let path = values.get(1)
        if !fs.exists(path) { eprintln("hfzf: "+argv.display_safe(path)+": No such file or directory"); return 2 }
        if fs.is_dir(path) { eprintln("hfzf: "+argv.display_safe(path)+": Is a directory"); return 2 }
        let data = fs.read_bytes(path)
        if data.len() == 0 && fs.file_size(path) > 0 { eprintln("hfzf: "+argv.display_safe(path)+": Permission denied"); return 2 }
        return run_options(data,query,mode,exact,limit,sort,score,color,sep,term)
    }
    var b = Bytes.new()
    while !sys.stdin_eof() {
        let s = sys.read_stdin_bytes(1)
        if !sys.stdin_eof() { b.push(str.byte_at(s,0)) }
    }
    run_options(b,query,mode,exact,limit,sort,score,color,sep,term)
}
